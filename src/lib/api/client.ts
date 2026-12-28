import createClient, { type Middleware } from 'openapi-fetch';
import { resolveTenantSlugFromLocation } from '#lib/config/tenants.ts';
import { isBrowser } from '#lib/utils/browser.ts';
import type { components, paths } from './schema.d.ts';

export type ApiSchemas = components['schemas'];
export type ProblemDetails = ApiSchemas['ProblemDetails'];
export type DispatchSseEvent = ApiSchemas['SseDispatchPayload'];

const TENANT_SLUG_STORAGE_KEY = 'crewboard_live_tenant_slug';
const DEFAULT_API_BASE_URL = 'http://127.0.0.1:8080';

export class ApiError extends Error {
	readonly status: number;
	readonly code: string;
	readonly detail: string;

	constructor(problem: Partial<ProblemDetails> | undefined, fallbackStatus: number) {
		const status = problem?.status ?? fallbackStatus;
		const code = problem?.code ?? 'request_failed';
		const detail = problem?.detail ?? `Request failed with status ${status}.`;
		super(detail);
		this.name = 'ApiError';
		this.status = status;
		this.code = code;
		this.detail = detail;
	}
}

export function getApiBaseUrl(): string {
	const envUrl = import.meta.env.VITE_API_BASE_URL as string | undefined;
	if (envUrl && envUrl.trim()) {
		return envUrl.trim().replace(/\/+$/, '');
	}
	return DEFAULT_API_BASE_URL;
}

export function getActiveTenantSlug(): string | null {
	if (!isBrowser) return null;
	const fromLocation = resolveTenantSlugFromLocation(
		window.location.hostname,
		window.location.search
	);
	if (fromLocation) return fromLocation;
	try {
		const saved = localStorage.getItem(TENANT_SLUG_STORAGE_KEY)?.trim().toLowerCase();
		return saved || null;
	} catch {
		return null;
	}
}

export function setActiveTenantSlug(slug: string | null): void {
	if (!isBrowser) return;
	const clean = slug?.trim().toLowerCase().replace(/[^a-z0-9-]/g, '') ?? '';
	try {
		if (clean) localStorage.setItem(TENANT_SLUG_STORAGE_KEY, clean);
		else localStorage.removeItem(TENANT_SLUG_STORAGE_KEY);
	} catch {
		// Ignore storage quota issues in private browsing
	}
}

function buildTenantHeaders(explicitSlug?: string | null): Record<string, string> {
	const slug = explicitSlug ?? getActiveTenantSlug();
	return slug ? { 'X-Tenant-Slug': slug } : {};
}

const tenantHeaderMiddleware: Middleware = {
	async onRequest({ request }) {
		if (!request.headers.has('X-Tenant-Slug')) {
			const slug = getActiveTenantSlug();
			if (slug) request.headers.set('X-Tenant-Slug', slug);
		}
		return request;
	}
};

export const api = createClient<paths>({
	baseUrl: getApiBaseUrl(),
	credentials: 'include'
});

api.use(tenantHeaderMiddleware);

/**
 * Unwraps an `openapi-fetch` result, throwing a typed RFC 7807 `ApiError` on failure.
 */
export function unwrapApi<T>(result: {
	data?: T;
	error?: unknown;
	response: Response;
}): T {
	if (result.error !== undefined || !result.response.ok) {
		const problem =
			result.error && typeof result.error === 'object'
				? (result.error as Partial<ProblemDetails>)
				: undefined;
		throw new ApiError(problem, result.response.status);
	}
	return result.data as T;
}

export interface SubscribeDispatchOptions {
	tenantSlug?: string | null;
	onEvent: (event: DispatchSseEvent) => void;
	onVisibilityRefresh?: () => void;
	onStatusChange?: (connected: boolean) => void;
}

/**
 * Subscribes to `GET /api/v1/events` over a streaming `fetch` request so both HttpOnly
 * session cookies (`credentials: 'include'`) and local dev `X-Tenant-Slug` headers work
 * seamlessly. Automatically reconnects with exponential backoff and triggers a refresh
 * when the browser tab returns to visibility.
 */
export function subscribeDispatchEvents(options: SubscribeDispatchOptions): () => void {
	if (!isBrowser) return () => {};

	let closed = false;
	let attempt = 0;
	let controller: AbortController | null = null;
	let reconnectTimer: ReturnType<typeof setTimeout> | null = null;

	const scheduleReconnect = () => {
		if (closed) return;
		options.onStatusChange?.(false);
		const delayMs = Math.min(15_000, 1000 * 2 ** Math.min(attempt, 4));
		attempt += 1;
		reconnectTimer = setTimeout(() => {
			void connect();
		}, delayMs);
	};

	const connect = async () => {
		if (closed) return;
		controller?.abort();
		controller = new AbortController();

		try {
			const res = await fetch(`${getApiBaseUrl()}/api/v1/events`, {
				method: 'GET',
				credentials: 'include',
				headers: {
					Accept: 'text/event-stream',
					...buildTenantHeaders(options.tenantSlug)
				},
				signal: controller.signal
			});

			if (!res.ok || !res.body) {
				if (res.status === 401 || res.status === 403) {
					options.onStatusChange?.(false);
					return;
				}
				scheduleReconnect();
				return;
			}

			attempt = 0;
			options.onStatusChange?.(true);

			const reader = res.body.getReader();
			const decoder = new TextDecoder();
			let buffer = '';

			while (!closed) {
				const { done, value } = await reader.read();
				if (done) break;
				buffer += decoder.decode(value, { stream: true });

				let boundary = buffer.indexOf('\n\n');
				while (boundary !== -1) {
					const rawBlock = buffer.slice(0, boundary);
					buffer = buffer.slice(boundary + 2);
					boundary = buffer.indexOf('\n\n');

					let dataLines: string[] = [];
					for (const line of rawBlock.split('\n')) {
						if (line.startsWith('data:')) {
							dataLines.push(line.slice(5).trim());
						}
					}
					if (dataLines.length > 0) {
						try {
							const parsed = JSON.parse(dataLines.join('\n')) as DispatchSseEvent;
							if (parsed && typeof parsed.kind === 'string') {
								options.onEvent(parsed);
							}
						} catch {
							// Ignore non-JSON keep-alive frames
						}
					}
				}
			}

			if (!closed) scheduleReconnect();
		} catch (err) {
			if (closed) return;
			if (err instanceof DOMException && err.name === 'AbortError') return;
			scheduleReconnect();
		}
	};

	const onVisibility = () => {
		if (document.visibilityState === 'visible' && !closed) {
			options.onVisibilityRefresh?.();
		}
	};

	document.addEventListener('visibilitychange', onVisibility);
	void connect();

	return () => {
		closed = true;
		document.removeEventListener('visibilitychange', onVisibility);
		if (reconnectTimer) clearTimeout(reconnectTimer);
		controller?.abort();
		options.onStatusChange?.(false);
	};
}
