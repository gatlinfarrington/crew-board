import {
	ApiError,
	api,
	subscribeDispatchEvents,
	unwrapApi,
	type ApiSchemas,
	type DispatchSseEvent
} from '#lib/api/client.ts';
import { auth } from '#lib/stores/auth.svelte.ts';

export type LiveCrew = ApiSchemas['CrewDto'];
export type LiveTimeOff = ApiSchemas['TimeOffDto'];
export type LiveProperty = ApiSchemas['PropertyDto'];
export type LiveJob = ApiSchemas['JobResponse'];
export type LiveJobOffice = ApiSchemas['JobOfficeDto'];
export type LiveJobDetail = ApiSchemas['JobDetailResponse'];
export type LiveJobStatus = ApiSchemas['JobStatus'];
export type LiveCustomerRequest = ApiSchemas['CustomerRequestDto'];
export type LiveCsvImportSummary = ApiSchemas['CsvImportSummaryDto'];
export type LiveAutoAssignResponse = ApiSchemas['AutoAssignResponse'];
export type LivePublicJobStatus = ApiSchemas['PublicJobStatusDto'];

export function isOfficeJob(job: LiveJob): job is LiveJobOffice {
	return 'estimatedCents' in job;
}

function todayIsoDate(): string {
	return new Date().toISOString().slice(0, 10);
}

class LiveDispatchStore {
	selectedDate = $state<string>(todayIsoDate());
	crews = $state<LiveCrew[]>([]);
	timeOff = $state<LiveTimeOff[]>([]);
	properties = $state<LiveProperty[]>([]);
	propertiesTotal = $state<number>(0);
	jobs = $state<LiveJob[]>([]);
	requests = $state<LiveCustomerRequest[]>([]);
	activeJobDetail = $state<LiveJobDetail | null>(null);

	loading = $state<boolean>(false);
	sseConnected = $state<boolean>(false);
	lastEvent = $state<DispatchSseEvent | null>(null);
	bannerMessage = $state<string | null>(null);
	bannerTone = $state<'success' | 'warning' | 'error'>('success');

	private bannerTimer: ReturnType<typeof setTimeout> | null = null;
	private stopSse: (() => void) | null = null;

	// O(1) indexed lookups per AGENTS.md performance guidelines
	crewsById = $derived(new Map(this.crews.map((c) => [c.id, c])));
	propertiesById = $derived(new Map(this.properties.map((p) => [p.id, p])));
	jobsById = $derived(new Map(this.jobs.map((j) => [j.id, j])));

	get newRequestCount(): number {
		return this.requests.filter((r) => r.status === 'new').length;
	}

	showBanner(message: string, tone: 'success' | 'warning' | 'error' = 'success') {
		this.bannerTone = tone;
		this.bannerMessage = message;
		if (this.bannerTimer) clearTimeout(this.bannerTimer);
		this.bannerTimer = setTimeout(() => {
			this.bannerMessage = null;
		}, 4000);
	}

	private handleError(err: unknown, fallback: string): string {
		const msg = err instanceof ApiError ? err.detail : fallback;
		this.showBanner(msg, 'error');
		return msg;
	}

	async loadAll(): Promise<void> {
		if (!auth.authenticated) return;
		this.loading = true;
		try {
			const tasks: Promise<unknown>[] = [
				this.loadCrews(),
				this.loadTimeOff(),
				this.loadProperties(),
				this.loadJobs()
			];
			if (auth.isOffice) {
				tasks.push(this.loadRequests());
			}
			await Promise.all(tasks);
		} catch (err) {
			this.handleError(err, 'Failed to sync workspace data.');
		} finally {
			this.loading = false;
		}
	}

	async loadCrews(): Promise<void> {
		const res = await api.GET('/api/v1/crews', {
			params: { query: { includeInactive: auth.isOffice } }
		});
		this.crews = unwrapApi(res);
	}

	async loadTimeOff(from?: string, to?: string): Promise<void> {
		const res = await api.GET('/api/v1/time-off', {
			params: {
				query: {
					from: from ?? this.selectedDate,
					to: to ?? this.selectedDate
				}
			}
		});
		this.timeOff = unwrapApi(res);
	}

	async loadProperties(q?: string): Promise<void> {
		const res = await api.GET('/api/v1/properties', {
			params: { query: { q: q?.trim() || undefined, limit: 100, offset: 0 } }
		});
		const data = unwrapApi(res);
		this.properties = data.items;
		this.propertiesTotal = data.total;
	}

	async loadJobs(date?: string): Promise<void> {
		const targetDate = date ?? this.selectedDate;
		const res = await api.GET('/api/v1/jobs', {
			params: { query: { date: targetDate } }
		});
		this.jobs = unwrapApi(res);
	}

	async loadRequests(): Promise<void> {
		if (!auth.isOffice) return;
		const res = await api.GET('/api/v1/requests');
		this.requests = unwrapApi(res);
	}

	async openJobDetail(jobId: string): Promise<LiveJobDetail | null> {
		try {
			const res = await api.GET('/api/v1/jobs/{id}', {
				params: { path: { id: jobId } }
			});
			this.activeJobDetail = unwrapApi(res);
			return this.activeJobDetail;
		} catch (err) {
			this.handleError(err, 'Unable to load work order.');
			return null;
		}
	}

	closeJobDetail() {
		this.activeJobDetail = null;
	}

	async setDate(nextDate: string): Promise<void> {
		this.selectedDate = nextDate;
		await Promise.all([this.loadJobs(nextDate), this.loadTimeOff(nextDate, nextDate)]);
	}

	async createCrew(body: ApiSchemas['CreateCrewRequest']): Promise<LiveCrew | null> {
		try {
			const res = await api.POST('/api/v1/crews', { body });
			const created = unwrapApi(res);
			await this.loadCrews();
			this.showBanner(`Saved — ${created.name} added`);
			return created;
		} catch (err) {
			this.handleError(err, 'Unable to create crew.');
			return null;
		}
	}

	async updateCrew(id: string, body: ApiSchemas['UpdateCrewRequest']): Promise<LiveCrew | null> {
		try {
			const res = await api.PATCH('/api/v1/crews/{id}', {
				params: { path: { id } },
				body
			});
			const updated = unwrapApi(res);
			await this.loadCrews();
			this.showBanner(`Saved — ${updated.name} updated`);
			return updated;
		} catch (err) {
			this.handleError(err, 'Unable to update crew.');
			return null;
		}
	}

	async createTimeOff(body: ApiSchemas['CreateTimeOffRequest']): Promise<LiveTimeOff | null> {
		try {
			const res = await api.POST('/api/v1/time-off', { body });
			const created = unwrapApi(res);
			await this.loadTimeOff();
			this.showBanner('Saved — time-off block added');
			return created;
		} catch (err) {
			this.handleError(err, 'Unable to add time-off block.');
			return null;
		}
	}

	async deleteTimeOff(id: string): Promise<boolean> {
		try {
			const res = await api.DELETE('/api/v1/time-off/{id}', {
				params: { path: { id } }
			});
			if (!res.response.ok) {
				unwrapApi(res);
			}
			await this.loadTimeOff();
			this.showBanner('Saved — time-off block removed');
			return true;
		} catch (err) {
			this.handleError(err, 'Unable to remove time-off block.');
			return false;
		}
	}

	async createProperty(body: ApiSchemas['CreatePropertyRequest']): Promise<LiveProperty | null> {
		try {
			const res = await api.POST('/api/v1/properties', { body });
			const created = unwrapApi(res);
			await this.loadProperties();
			this.showBanner(`Saved — ${created.street} added`);
			return created;
		} catch (err) {
			this.handleError(err, 'Unable to create property.');
			return null;
		}
	}

	async importCustomersCsv(csv: string): Promise<LiveCsvImportSummary | null> {
		try {
			const res = await api.POST('/api/v1/import/customers', { body: { csv } });
			const summary = unwrapApi(res);
			await this.loadProperties();
			this.showBanner(
				`Imported CSV — ${summary.created} created, ${summary.updated} updated, ${summary.skipped} skipped`,
				summary.errors.length > 0 ? 'warning' : 'success'
			);
			return summary;
		} catch (err) {
			this.handleError(err, 'CSV import failed.');
			return null;
		}
	}

	async createJob(body: ApiSchemas['CreateJobRequest']): Promise<LiveJobDetail | null> {
		try {
			const res = await api.POST('/api/v1/jobs', { body });
			const created = unwrapApi(res);
			await this.loadJobs();
			this.showBanner(`Saved — ${created.jobNumber} scheduled`);
			return created;
		} catch (err) {
			this.handleError(err, 'Unable to create work order.');
			return null;
		}
	}

	async moveJob(
		jobId: string,
		body: ApiSchemas['MoveJobRequest']
	): Promise<{ ok: boolean; conflict?: string }> {
		try {
			const res = await api.PATCH('/api/v1/jobs/{id}/move', {
				params: { path: { id: jobId } },
				body
			});
			unwrapApi(res);
			await this.loadJobs();
			if (this.activeJobDetail?.id === jobId) {
				await this.openJobDetail(jobId);
			}
			this.showBanner('Saved — work order moved');
			return { ok: true };
		} catch (err) {
			const msg = this.handleError(err, 'Unable to move work order.');
			if (err instanceof ApiError && err.status === 409) {
				await this.loadJobs();
				return { ok: false, conflict: msg };
			}
			return { ok: false };
		}
	}

	async updateJobStatus(jobId: string, status: LiveJobStatus): Promise<boolean> {
		try {
			const res = await api.POST('/api/v1/jobs/{id}/status', {
				params: { path: { id: jobId } },
				body: { status }
			});
			unwrapApi(res);
			await this.loadJobs();
			if (this.activeJobDetail?.id === jobId) {
				await this.openJobDetail(jobId);
			}
			this.showBanner(`Saved — status updated to ${status.replace('_', ' ')}`);
			return true;
		} catch (err) {
			this.handleError(err, 'Unable to update job status.');
			return false;
		}
	}

	async toggleChecklist(jobId: string, itemId: string, done: boolean): Promise<boolean> {
		try {
			const res = await api.PATCH('/api/v1/jobs/{id}/checklist/{item_id}', {
				params: { path: { id: jobId, item_id: itemId } },
				body: { done }
			});
			unwrapApi(res);
			if (this.activeJobDetail?.id === jobId) {
				await this.openJobDetail(jobId);
			}
			return true;
		} catch (err) {
			this.handleError(err, 'Unable to update checklist item.');
			return false;
		}
	}

	async addFieldNote(jobId: string, body: string, customerVisible = false): Promise<boolean> {
		try {
			const res = await api.POST('/api/v1/jobs/{id}/notes', {
				params: { path: { id: jobId } },
				body: { body, customerVisible }
			});
			unwrapApi(res);
			if (this.activeJobDetail?.id === jobId) {
				await this.openJobDetail(jobId);
			}
			this.showBanner('Saved — field note appended');
			return true;
		} catch (err) {
			this.handleError(err, 'Unable to add field note.');
			return false;
		}
	}

	async autoAssignForDate(date?: string): Promise<LiveAutoAssignResponse | null> {
		try {
			const res = await api.POST('/api/v1/jobs/auto-assign', {
				body: { date: date ?? this.selectedDate }
			});
			const result = unwrapApi(res);
			await this.loadJobs();
			this.showBanner(
				result.assigned.length > 0
					? `Auto-assigned ${result.assigned.length} work order(s)${result.skipped.length ? `, ${result.skipped.length} skipped` : ''}`
					: 'No unassigned jobs could be placed in open crew windows',
				result.skipped.length > 0 ? 'warning' : 'success'
			);
			return result;
		} catch (err) {
			this.handleError(err, 'Auto-assign failed.');
			return null;
		}
	}

	async scheduleRequest(
		requestId: string,
		body: ApiSchemas['ScheduleRequestPayload'] = {}
	): Promise<boolean> {
		try {
			const res = await api.POST('/api/v1/requests/{id}/schedule', {
				params: { path: { id: requestId } },
				body
			});
			const scheduled = unwrapApi(res);
			await Promise.all([this.loadRequests(), this.loadJobs(), this.loadProperties()]);
			this.showBanner(`Saved — ${scheduled.job.jobNumber} placed on schedule`);
			return true;
		} catch (err) {
			this.handleError(err, 'Unable to schedule request.');
			return false;
		}
	}

	async archiveRequest(requestId: string): Promise<boolean> {
		try {
			const res = await api.PATCH('/api/v1/requests/{id}', {
				params: { path: { id: requestId } },
				body: { status: 'archived' }
			});
			unwrapApi(res);
			await this.loadRequests();
			this.showBanner('Saved — request archived');
			return true;
		} catch (err) {
			this.handleError(err, 'Unable to update request.');
			return false;
		}
	}

	async updateSettings(body: ApiSchemas['UpdateTenantSettingsRequest']): Promise<boolean> {
		try {
			const res = await api.PATCH('/api/v1/tenant/settings', { body });
			unwrapApi(res);
			await auth.refresh();
			this.showBanner('Saved — shop settings updated');
			return true;
		} catch (err) {
			this.handleError(err, 'Unable to save shop settings.');
			return false;
		}
	}

	connectSse(): void {
		this.disconnectSse();
		this.stopSse = subscribeDispatchEvents({
			tenantSlug: auth.tenantSlug,
			onStatusChange: (connected) => {
				this.sseConnected = connected;
			},
			onVisibilityRefresh: () => {
				void this.loadAll();
			},
			onEvent: (event) => {
				this.lastEvent = event;
				if (event.kind.startsWith('job.')) {
					void this.loadJobs();
					if (this.activeJobDetail?.id === event.entityId) {
						void this.openJobDetail(event.entityId);
					}
				} else if (event.kind.startsWith('request.')) {
					void this.loadRequests();
					if (event.kind === 'request.scheduled') {
						void this.loadJobs();
						void this.loadProperties();
					}
				} else if (event.kind === 'crew.changed') {
					void this.loadCrews();
				} else if (event.kind === 'time_off.changed') {
					void this.loadTimeOff();
				}
			}
		});
	}

	disconnectSse(): void {
		this.stopSse?.();
		this.stopSse = null;
		this.sseConnected = false;
	}
}

export const live = new LiveDispatchStore();
