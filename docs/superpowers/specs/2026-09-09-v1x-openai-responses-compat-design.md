# v1.x OpenAI /v1/responses 完整兼容（透传修复 + 辅助端点）

> 扩展并部分取代 `2026-05-15-openai-responses-endpoint-design.md`（裸透传设计）。

## 背景

`release-1.x` 分支自 2026-05 起已有 `POST /v1/responses` 裸透传（`main.rs` 路由 → `proxy.rs::responses()`，复用 `ProxyProtocol::OpenAI`）。实际存在以下缺陷：

1. **流式请求 400**：`proxy.rs` 会给所有流式 OpenAI 协议请求注入 `stream_options: {"include_usage": true}`，Responses API 不支持该参数，官方 OpenAI 直接拒绝。
2. **计量/计费为零**：`workers.rs::parse_usage` 只认 `prompt_tokens`/`completion_tokens`；Responses API 返回 `usage.input_tokens`/`output_tokens`/`input_tokens_details.cached_tokens`，流式时 usage 嵌套在 `response.completed` 事件的 `response.usage`。当前全部解析为 0。
3. **审计无法区分**：protocol 字段记录为 `openai`，看不出 /v1/responses 流量。
4. **辅助端点缺失**：旧 spec 提出的 `responses_detail`（GET）从未实现；GET 请求无 body、无 model 字段，现有「按 model 路由」机制无法适用。

## 目标

- `POST /v1/responses` 非流式/流式透传完全可用（官方 OpenAI 兼容上游）。
- usage/计费按 Responses API 格式正确解析并入库（含缓存 token 归一化）。
- 审计/用量记录区分 `openai_responses` 协议。
- 支持 `GET /v1/responses/:id`、`POST /v1/responses/:id/cancel`、`DELETE /v1/responses/:id`，通过 DB 持久化的 response_id → channel 映射路由。

## 非目标

- Responses ↔ Chat Completions 协议转换（v2 考虑）。
- `GET /v1/responses/:id/input_items`（机制相同，以后按需加）。
- `response.failed` 事件触发渠道熔断（通常是内容/策略失败，非渠道健康问题）。
- 渠道连通性测试（channel test）路径变更。

## 设计

### 1. 新增协议变体

- `crates/api/src/proxy.rs`：`ProxyProtocol` 增加 `OpenaiResponses`。
- `crates/storage/src/types.rs`：`Protocol` 增加 `OpenaiResponses`（serde snake_case → `"openai_responses"`）。
- `responses()` handler 改用新变体（request_path 仍为 `/v1/responses`）。
- 所有 `match protocol` 分支补齐：
  - `build_upstream_url`：与 OpenAI 相同——strip `/v1` 前缀后拼接到 endpoint（endpoint 已含 `/v1`，得到 `{endpoint}/responses`）。
  - endpoint 选择：复用 `endpoint_openai`。
  - 上游请求头：与 OpenAI 相同（`Authorization: Bearer` + `Content-Type`）。
  - 审计 protocol：`"openai_responses"`。
- 字符串映射补 arm：`storage/postgres.rs`（读写两个方向）、audit-worker、usage-worker。`_ =>` 默认分支保证旧数据兼容（旧值仍为 `openai`）。

### 2. 修复流式 stream_options 注入

注入条件保持只匹配 `ProxyProtocol::OpenAI`。`OpenaiResponses` 不注入、不改写——`response.completed` 事件自带 usage。

### 3. 计量解析（`parse_usage` 新增 arm）

- **非流式**：`usage.input_tokens`（含缓存）、`usage.output_tokens`、`usage.input_tokens_details.cached_tokens`。
- **归一化**（遵循 CLAUDE.md 存储约定）：
  - `input_tokens 列 = input_tokens − cached_tokens`（非缓存输入）
  - `cache_read_tokens 列 = cached_tokens`
  - `output_tokens 列 = output_tokens`（`output_tokens_details.reasoning_tokens` 是 output 子集，按 output 计费，与 chat completions 口径一致）
- **流式**：沿用「取最后一个含 usage 的 `data:` 行」扫描，提取时先试顶层 `usage`，再试 `response.usage`（`response.completed`/`response.failed` 事件）。流无 `[DONE]` 哨兵、靠 EOF ��束，现有循环已兼容。

### 4. SSE 错误检测（维持现状）

熔断只认 `event: error`（Responses API 错误事件同名）。`response.failed` 只作为终态事件透传，不熔断。

### 5. Response ID 捕获

- 非流式：200 后解析响应 body 的顶层 `id`（如 `resp_xxx`）。
- 流式：`process_sse_stream` 中从首个携带 `response` 对象的事件（`response.created`）提取 `response.id`。
- 写映射为 best-effort：失败仅 `warn` 日志，不影响客户端响应。

### 6. 映射表（新 migration）

```sql
CREATE TABLE response_mappings (
    response_id TEXT PRIMARY KEY,
    channel_id  TEXT NOT NULL,
    model_name  TEXT,
    key_id      TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

- Storage trait 新增：`insert_response_mapping`（upsert 语义）、`get_response_mapping`、`delete_response_mapping`。
- **保留期 30 天**（对齐 OpenAI response 上游保留期）：gateway 启动每小时一次的 tokio 定时任务删除过期行。

### 7. 辅助端点

路由：

- `GET /v1/responses/:id` — retrieve
- `POST /v1/responses/:id/cancel` — 取消进行中的响应
- `DELETE /v1/responses/:id` — 删除（上游成功后同步删除本地映射行）

流程：Bearer 认证（复用现有 API key 校验链：enabled 检查；余额检查不适用——无 token 消耗）→ 查映射 → `registry.resolve(channel_id)` 取 endpoint + 上游 key → 映射不存在或渠道不可解析 → 404 → 拼 URL（`{endpoint_openai}/responses/{id}` 或 `.../cancel`）→ 转发 → 原样透传响应与状态码。

**安全**：`response_id` 必须匹配 `^[A-Za-z0-9_-]+$` 才可用于拼上游 URL（axum Path 解码 `%2F`，不可直接信任路径参数），不匹配返回 400。

**审计**：辅助请求记录审计行（protocol=`openai_responses`、model 取映射行、tokens None、cost 0、request_body 为空）。

### 8. 可测性重构（小）

`proxy_route_and_forward` 中内联的 body 改写逻辑（model 重写 + stream_options 注入）抽为纯函数：

```rust
fn prepare_upstream_body(
    protocol: ProxyProtocol,
    req_json: &serde_json::Value,
    upstream_name: &str,
    model_name: &str,
    is_stream: bool,
) -> String
```

行为不变，仅使「Responses 不注入 stream_options」可单测。

### 9. 测试策略

**单元测试**：

- `parse_usage`：openai_responses 非流式（含 cached_tokens 归一化）、流式嵌套 `response.usage`。
- `build_upstream_url`：`OpenaiResponses` 变体。
- `prepare_upstream_body`：OpenAI 流式注入、Responses 流式不注入、model 重写。
- `response_id` 校验：合法/含 `%2F`/含斜杠。

**集成测试**（沿用现有 真 Postgres + axum app + mock registry 模式）：`tests/common/` 新增 `spawn_mock_upstream`（本地 axum canned 上游）：

- POST 非流式/流式成功 → `response_mappings` 行正确写入。
- GET retrieve / POST cancel / DELETE → 命中 mock 上游、透传响应；DELETE 后映射行删除。
- 映射缺失 → 404；渠道不可解析 → 404。
- 流式 `response.completed` 嵌套 usage → 审计 usage 正确。

### 10. 前端小改

- `web/src/types/index.ts`：protocol 联合类型（`'openai' | 'anthropic'`）补 `'openai_responses'`。
- `web/src/pages/Users.tsx` Badge 颜色映射补分支；涉及 protocol 展示/筛选处同步兜底。

## 变更文件清单

| 文件 | 变更 |
|------|------|
| `crates/api/src/proxy.rs` | `ProxyProtocol::OpenaiResponses`、handler、match 分支、`prepare_upstream_body`、ID 捕获、辅助端点 handler |
| `crates/api/src/workers.rs` | `parse_usage` 新 arm |
| `crates/storage/src/types.rs` | `Protocol::OpenaiResponses` |
| `crates/storage/src/postgres.rs` | 字符串映射 + `response_mappings` migration + 三个 trait 方法 |
| `crates/audit-worker/src/main.rs`、`crates/usage-worker/src/main.rs` | 字符串映射补 arm |
| `crates/gateway/src/main.rs` | 新路由 + 映射清理定时任务 |
| `crates/api/tests/` | 单测 + 集成测试 + mock upstream helper |
| `web/src/types/index.ts`、`web/src/pages/Users.tsx` 等 | protocol 展示小改 |

## 成功标准

1. 流式 `POST /v1/responses` 经网关到官方 OpenAI 兼容上游不再 400，SSE 事件完整透传。
2. 非流式/流式请求的 input/output/cache_read tokens 与 cost 正确入库（与上游 usage 对账一致）。
3. 审计/用量行 protocol 显示 `openai_responses`。
4. `GET /v1/responses/:id` / cancel / DELETE 端到端可用，重启网关后仍可路由（DB 持久化）。
5. `cargo test --workspace` 与前端 `npm test` 全绿。

## 风险

- **匹配遗漏**：新增 enum 变体后编译器会强制补齐所有 match，风险低。
- **映射表体积**：30 天 TTL + 定时清理可控；POST 高频场景写入为单行 upsert，无热点。
- **多渠道同 response_id 前缀冲突**：response_id 为全局主键，不同上游渠道的 ID 冲突概率可忽略（OpenAI ID 全局唯一）；非 OpenAI 兼容上游若 ID 撞车，以最新 upsert 为准。
