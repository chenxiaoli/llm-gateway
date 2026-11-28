import { adminApiClient } from './client';
import type { PaginatedResponse, UpdateUserRequest, UserResponse } from '../types';

export async function listUsers(page = 1, pageSize = 20): Promise<PaginatedResponse<UserResponse>> {
  const { data } = await adminApiClient.get<PaginatedResponse<UserResponse>>('/users', {
    params: { page, page_size: pageSize },
  });
  return data;
}

export async function updateUser(id: string, input: UpdateUserRequest): Promise<UserResponse> {
  const { data } = await adminApiClient.patch<UserResponse>(`/users/${id}`, input);
  return data;
}

export async function setUserPassword(id: string, newPassword: string): Promise<UserResponse> {
  const { data } = await adminApiClient.patch<UserResponse>(`/users/${id}/password`, {
    new_password: newPassword,
  });
  return data;
}

export async function deleteUser(id: string): Promise<void> {
  await adminApiClient.delete(`/users/${id}`);
}
