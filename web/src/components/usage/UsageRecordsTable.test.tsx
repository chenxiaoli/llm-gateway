import { describe, it, expect } from 'vitest';
import type { ComponentProps } from 'react';
import { renderWithProviders } from '../../test/render';
import { screen } from '@testing-library/react';
import { UsageRecordsTable } from './UsageRecordsTable';
import type { UsageRecord } from '../../types';

const record: UsageRecord = {
  id: 'u-1',
  request_id: 'req-1',
  key_id: 'key-abcdef12',
  key_name: 'Production Claude Code',
  model_name: 'glm-5.2',
  provider_id: 'p1',
  channel_id: 'ch-1',
  user_id: 'user-1',
  protocol: 'openai',
  input_tokens: 10,
  output_tokens: 20,
  cache_read_tokens: 0,
  cache_creation_tokens: 0,
  cost: 100,
  pricing_policy: null,
  weighted_tokens: 50,
  created_at: '2026-07-01T00:00:00Z',
};

function renderTable(props: Partial<ComponentProps<typeof UsageRecordsTable>> = {}) {
  return renderWithProviders(
    <UsageRecordsTable
      items={[record]}
      total={1}
      page={1}
      pageSize={20}
      loading={false}
      onPageChange={() => {}}
      {...props}
    />,
  );
}

describe('UsageRecordsTable', () => {
  it('leaves the owner columns out when no names are given', () => {
    renderTable();

    expect(screen.getAllByRole('columnheader')).toHaveLength(10);
    expect(screen.queryByText('Username')).not.toBeInTheDocument();
    expect(screen.queryByText('Channel')).not.toBeInTheDocument();
  });

  it('shows the owner names when the names are given', () => {
    renderTable({
      userNames: { 'user-1': 'alice' },
      channelNames: { 'ch-1': 'primary' },
    });

    expect(screen.getAllByRole('columnheader')).toHaveLength(12);
    expect(screen.getByText('Username')).toBeInTheDocument();
    expect(screen.getByText('Channel')).toBeInTheDocument();
    expect(screen.getByText('alice')).toBeInTheDocument();
    expect(screen.getByText('primary')).toBeInTheDocument();
  });

  it('falls back to the raw ids when the names are unknown', () => {
    renderTable({ userNames: {}, channelNames: {} });

    expect(screen.getByText('user-1')).toBeInTheDocument();
    expect(screen.getByText('ch-1')).toBeInTheDocument();
  });

  it('spans every rendered column in the empty state', () => {
    renderTable({ items: [], total: 0, userNames: {}, channelNames: {} });

    const emptyCell = screen.getByText(/No usage data|暂无用量数据/);
    expect(emptyCell).toHaveAttribute('colspan', String(screen.getAllByRole('columnheader').length));
    expect(screen.getAllByRole('columnheader')).toHaveLength(12);
  });

  it('spans the base columns when there are no owner columns', () => {
    renderTable({ items: [], total: 0 });

    const emptyCell = screen.getByText(/No usage data|暂无用量数据/);
    expect(emptyCell).toHaveAttribute('colspan', '10');
    expect(screen.getAllByRole('columnheader')).toHaveLength(10);
  });

  it('keeps the owner headers between the key and the model', () => {
    renderTable({
      userNames: { 'user-1': 'alice' },
      channelNames: { 'ch-1': 'primary' },
    });

    expect(screen.getAllByRole('columnheader').map((th) => th.textContent)).toEqual([
      'Request ID',
      'Time',
      'Key',
      'Username',
      'Channel',
      'Model',
      'Protocol',
      'Input',
      'Cache Read',
      'Cache Created',
      'Output',
      'Cost',
    ]);
  });
});
