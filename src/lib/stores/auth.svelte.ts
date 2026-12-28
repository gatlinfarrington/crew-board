import {
	ApiError,
	api,
	getActiveTenantSlug,
	setActiveTenantSlug,
	unwrapApi,
	type ApiSchemas
} from '#lib/api/client.ts';

export type AuthUser = ApiSchemas['AuthUserDto'];
export type PublicTenantConfig = ApiSchemas['PublicTenantConfigDto'];

class AuthStore {
	user = $state<AuthUser | null>(null);
	tenant = $state<PublicTenantConfig | null>(null);
	tenantSlug = $state<string>(getActiveTenantSlug() ?? 'sonoranridge');
	loading = $state<boolean>(false);
	initialized = $state<boolean>(false);
	mfaRequired = $state<boolean>(false);
	error = $state<string | null>(null);

	get authenticated(): boolean {
		return this.user !== null;
	}

	get isOffice(): boolean {
		return this.user?.role === 'owner' || this.user?.role === 'dispatcher';
	}

	get isOwner(): boolean {
		return this.user?.role === 'owner';
	}

	setTenantSlug(slug: string) {
		const clean = slug.trim().toLowerCase().replace(/[^a-z0-9-]/g, '');
		this.tenantSlug = clean;
		setActiveTenantSlug(clean || null);
	}

	async refresh(): Promise<boolean> {
		this.loading = true;
		this.error = null;
		setActiveTenantSlug(this.tenantSlug || null);
		try {
			const res = await api.GET('/api/v1/auth/me');
			if (res.response.status === 401 || res.response.status === 404) {
				this.user = null;
				this.tenant = null;
				this.initialized = true;
				return false;
			}
			const data = unwrapApi(res);
			this.user = data.user;
			this.tenant = data.tenant;
			this.initialized = true;
			return true;
		} catch (err) {
			this.user = null;
			this.tenant = null;
			this.initialized = true;
			if (err instanceof ApiError && err.status !== 401) {
				this.error = err.detail;
			}
			return false;
		} finally {
			this.loading = false;
		}
	}

	async login(email: string, password: string, mfaCode?: string): Promise<boolean> {
		this.loading = true;
		this.error = null;
		setActiveTenantSlug(this.tenantSlug || null);
		try {
			const res = await api.POST('/api/v1/auth/login', {
				body: {
					email: email.trim(),
					password,
					mfaCode: mfaCode?.trim() || null,
					clientKind: 'web'
				}
			});
			const data = unwrapApi(res);
			this.user = data.user;
			this.tenant = data.tenant;
			this.mfaRequired = false;
			this.initialized = true;
			return true;
		} catch (err) {
			if (err instanceof ApiError) {
				if (err.code === 'mfa_required') {
					this.mfaRequired = true;
					this.error = err.detail;
					return false;
				}
				this.error = err.detail;
			} else {
				this.error = 'Unable to reach the CrewBoard API server.';
			}
			return false;
		} finally {
			this.loading = false;
		}
	}

	async logout(): Promise<void> {
		this.loading = true;
		try {
			await api.POST('/api/v1/auth/logout');
		} catch {
			// Best-effort server revoke; clear local session state either way
		} finally {
			this.user = null;
			this.tenant = null;
			this.mfaRequired = false;
			this.error = null;
			this.loading = false;
		}
	}
}

export const auth = new AuthStore();
