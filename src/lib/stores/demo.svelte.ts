import {
	DEFAULT_FEATURES,
	INITIAL_TENANTS,
	normalizeSubdomain,
	resolveTenantSlugFromLocation,
	tenantHostUrl
} from '#lib/config/tenants.ts';
import { isBrowser } from '#lib/utils/browser.ts';
import {
	billingLabel,
	formatCompactWindow,
	formatCurrency,
	formatHour,
	formatWindow,
	STATUS_META,
	STATUS_TONE
} from '#lib/utils/format.ts';
import {
	DEMO_TODAY,
	INITIAL_CREWS,
	INITIAL_EQUIPMENT,
	INITIAL_JOBS,
	INITIAL_PROPERTIES,
	INITIAL_REQUESTS,
	INITIAL_TIME_OFF,
	TRADE_PRESETS
} from '#lib/data/seed.ts';
import type {
	BillingStatus,
	Crew,
	CustomerRequest,
	EnabledModules,
	EquipmentItem,
	Job,
	JobStatus,
	PropertyAddress,
	ShopSettings,
	TenantFeatures,
	TimeOffBlock,
	TradePresetId
} from '#lib/types/fsm.ts';

const STORAGE_KEY = 'crewboard_demo_state_v5';

type JobAddress = Pick<PropertyAddress, 'street' | 'city' | 'zip' | 'customerName' | 'customerPhone'>
	& Partial<Pick<PropertyAddress, 'customerEmail' | 'accessNotes'>>;

interface PersistedState {
	tenants: ShopSettings[];
	activeTenantId: string;
	crews: Crew[];
	properties: PropertyAddress[];
	jobs: Job[];
	requests: CustomerRequest[];
	equipment: EquipmentItem[];
	timeOff: TimeOffBlock[];
}

function hydrateTenant(raw: Partial<ShopSettings>, fallback: ShopSettings): ShopSettings {
	return {
		...fallback,
		...raw,
		modules: { ...fallback.modules, ...(raw.modules ?? {}) },
		features: { ...DEFAULT_FEATURES, ...fallback.features, ...(raw.features ?? {}) },
		printFields: { ...fallback.printFields, ...(raw.printFields ?? {}) }
	};
}

function cloneSeed(): PersistedState {
	return structuredClone({
		tenants: INITIAL_TENANTS,
		activeTenantId: INITIAL_TENANTS[0]!.tenantId,
		crews: INITIAL_CREWS,
		properties: INITIAL_PROPERTIES,
		jobs: INITIAL_JOBS,
		requests: INITIAL_REQUESTS,
		equipment: INITIAL_EQUIPMENT,
		timeOff: INITIAL_TIME_OFF
	});
}

function loadState(): PersistedState {
	const fallback = cloneSeed();
	if (!isBrowser) return fallback;
	let state = fallback;
	try {
		const raw = localStorage.getItem(STORAGE_KEY);
		if (raw) {
			const parsed = JSON.parse(raw) as Partial<PersistedState>;
			const tenants =
				Array.isArray(parsed.tenants) && parsed.tenants.length > 0
					? parsed.tenants.map((t, idx) =>
							hydrateTenant(t, fallback.tenants[idx] ?? fallback.tenants[0]!)
						)
					: fallback.tenants;
			const activeTenantId = tenants.some((t) => t.tenantId === parsed.activeTenantId)
				? (parsed.activeTenantId as string)
				: tenants[0]!.tenantId;
			state = {
				tenants,
				activeTenantId,
				crews: parsed.crews ?? fallback.crews,
				properties: parsed.properties ?? fallback.properties,
				jobs: parsed.jobs ?? fallback.jobs,
				requests: parsed.requests ?? fallback.requests,
				equipment: parsed.equipment ?? fallback.equipment,
				timeOff: parsed.timeOff ?? fallback.timeOff
			};
		}
	} catch {
		state = fallback;
	}

	// Subdomain or `?tenant=<slug>` overrides active tenant on boot (mirrors production Host routing)
	const slug = resolveTenantSlugFromLocation(window.location.hostname, window.location.search);
	if (slug) {
		const matched = state.tenants.find((t) => t.subdomain.toLowerCase() === slug);
		if (matched) state.activeTenantId = matched.tenantId;
	}
	return state;
}

class DemoStore {
	tenants = $state<ShopSettings[]>(structuredClone(INITIAL_TENANTS));
	activeTenantId = $state<string>(INITIAL_TENANTS[0]!.tenantId);
	crews = $state<Crew[]>(INITIAL_CREWS);
	properties = $state<PropertyAddress[]>(INITIAL_PROPERTIES);
	jobs = $state<Job[]>(INITIAL_JOBS);
	requests = $state<CustomerRequest[]>(INITIAL_REQUESTS);
	equipment = $state<EquipmentItem[]>(INITIAL_EQUIPMENT);
	timeOff = $state<TimeOffBlock[]>(INITIAL_TIME_OFF);

	// Shared UI overlay states
	selectedDate = $state<string>(DEMO_TODAY);
	activeJobId = $state<string | null>(null);
	newJobOpen = $state<boolean>(false);
	newJobPrefillPropertyId = $state<string | null>(null);
	bannerMessage = $state<string | null>(null);
	bannerTone = $state<'success' | 'warning'>('success');
	private bannerTimer: ReturnType<typeof setTimeout> | null = null;

	// O(1) indexed lookups so dense dispatch boards & tables never scan linearly
	private tenantsById = $derived(new Map(this.tenants.map((t) => [t.tenantId, t])));
	private propertiesById = $derived(new Map(this.properties.map((p) => [p.id, p])));
	private crewsById = $derived(new Map(this.crews.map((c) => [c.id, c])));
	private jobsById = $derived(new Map(this.jobs.map((j) => [j.id, j])));
	private jobsByPropertyId = $derived.by(() => {
		const map = new Map<string, Job[]>();
		for (const job of this.jobs) {
			const bucket = map.get(job.propertyId);
			if (bucket) bucket.push(job);
			else map.set(job.propertyId, [job]);
		}
		for (const bucket of map.values()) {
			bucket.sort((a, b) => (a.date < b.date ? 1 : a.date > b.date ? -1 : a.startHour - b.startHour));
		}
		return map;
	});

	private checkedOutByCrewId = $derived.by(() => {
		const map = new Map<string, EquipmentItem[]>();
		for (const item of this.equipment) {
			if (item.status !== 'checked_out' || !item.assignedCrewId) continue;
			const bucket = map.get(item.assignedCrewId);
			if (bucket) bucket.push(item);
			else map.set(item.assignedCrewId, [item]);
		}
		return map;
	});

	constructor() {
		const initial = loadState();
		this.tenants = initial.tenants;
		this.activeTenantId = initial.activeTenantId;
		this.crews = initial.crews;
		this.properties = initial.properties;
		this.jobs = initial.jobs;
		this.requests = initial.requests;
		this.equipment = initial.equipment;
		this.timeOff = initial.timeOff;
	}

	private persist() {
		if (!isBrowser) return;
		try {
			const payload: PersistedState = {
				tenants: this.tenants,
				activeTenantId: this.activeTenantId,
				crews: this.crews,
				properties: this.properties,
				jobs: this.jobs,
				requests: this.requests,
				equipment: this.equipment,
				timeOff: this.timeOff
			};
			localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
		} catch {
			// Ignore storage quota issues in private browsing
		}
	}

	get settings(): ShopSettings {
		return this.tenantsById.get(this.activeTenantId) ?? this.tenants[0]!;
	}

	get modules(): EnabledModules {
		return this.settings.modules;
	}

	get features(): TenantFeatures {
		return this.settings.features;
	}

	get tenantHost(): string {
		return tenantHostUrl(this.settings);
	}

	showBanner(message: string, tone: 'success' | 'warning' = 'success') {
		this.bannerTone = tone;
		this.bannerMessage = message;
		if (this.bannerTimer) clearTimeout(this.bannerTimer);
		this.bannerTimer = setTimeout(() => {
			this.bannerMessage = null;
		}, 3400);
	}

	get termSingular(): string {
		return this.settings.terminology;
	}

	get termPlural(): string {
		return `${this.settings.terminology}s`;
	}

	get newRequestCount(): number {
		return this.requests.filter((r) => r.status === 'new').length;
	}

	get activeJob(): Job | null {
		if (!this.activeJobId) return null;
		return this.jobsById.get(this.activeJobId) ?? null;
	}

	getProperty(propertyId: string): PropertyAddress | undefined {
		return this.propertiesById.get(propertyId);
	}

	getCrew(crewId: string | null): Crew | undefined {
		if (!crewId) return undefined;
		return this.crewsById.get(crewId);
	}

	getJob(jobId: string | null): Job | undefined {
		if (!jobId) return undefined;
		return this.jobsById.get(jobId);
	}

	getJobsForProperty(propertyId: string): Job[] {
		return this.jobsByPropertyId.get(propertyId) ?? [];
	}

	getCheckedOutEquipmentForCrew(crewId: string): EquipmentItem[] {
		return this.checkedOutByCrewId.get(crewId) ?? [];
	}

	addTimeOff(input: Omit<TimeOffBlock, 'id'>): TimeOffBlock {
		const block: TimeOffBlock = {
			id: `to-${Date.now()}`,
			...input,
			reason: input.reason.trim() || 'Unavailable'
		};
		this.timeOff = [...this.timeOff, block];
		this.persist();
		const who = block.memberName ?? this.getCrew(block.crewId)?.name ?? this.termSingular;
		this.showBanner(`Saved — time off added for ${who}`);
		return block;
	}

	removeTimeOff(id: string) {
		this.timeOff = this.timeOff.filter((t) => t.id !== id);
		this.persist();
		this.showBanner('Saved — time off removed');
	}

	openJobDrawer(jobId: string) {
		this.activeJobId = jobId;
	}

	closeJobDrawer() {
		this.activeJobId = null;
	}

	openNewJobModal(propertyId: string | null = null) {
		this.newJobPrefillPropertyId = propertyId;
		this.newJobOpen = true;
	}

	closeNewJobModal() {
		this.newJobOpen = false;
		this.newJobPrefillPropertyId = null;
	}

	private nextJobNumber(): string {
		const maxNum = this.jobs.reduce((acc, j) => {
			const parsed = Number.parseInt(j.jobNumber.replace(/\D/g, ''), 10);
			return Number.isNaN(parsed) ? acc : Math.max(acc, parsed);
		}, 2659);
		return `WO-${maxNum + 1}`;
	}

	findAddress(address: Pick<JobAddress, 'street' | 'city' | 'zip'>) {
		const normalize = (value: string) => value.trim().toLowerCase().replace(/\s+/g, ' ');
		return this.properties.find(p =>
			normalize(p.street) === normalize(address.street) &&
			normalize(p.city) === normalize(address.city) &&
			p.zip.slice(0, 5) === address.zip.trim().slice(0, 5)
		);
	}

	private addressForJob(address: JobAddress) {
		const existing = this.findAddress(address);
		if (existing) return existing.id;
		const property: PropertyAddress = {
			id: `prop-${Date.now()}`,
			street: address.street.trim(),
			city: address.city.trim(),
			state: 'AZ',
			zip: address.zip.trim(),
			customerName: address.customerName.trim(),
			customerPhone: address.customerPhone.trim(),
			customerEmail: address.customerEmail?.trim() ?? '',
			propertyType: 'Residential',
			gateCode: '',
			accessNotes: address.accessNotes?.trim() ?? ''
		};
		this.properties = [property, ...this.properties];
		return property.id;
	}

	createJob(input: {
		title: string;
		tradeTag: string;
		crewId: string | null;
		date: string;
		startHour: number;
		durationHours: number;
		amount: number;
		officeNotes: string;
		crewNotes: string;
	} & ({ propertyId: string } | { address: JobAddress })): Job {
		const jobNumber = this.nextJobNumber();
		const id = `job-${Date.now()}`;
		const preset = TRADE_PRESETS[this.settings.tradePreset];
		const job: Job = {
			id,
			jobNumber,
			title: input.title.trim(),
			tradeTag: input.tradeTag.trim() || preset.label,
			propertyId: 'address' in input ? this.addressForJob(input.address) : input.propertyId,
			crewId: input.crewId,
			date: input.date,
			startHour: input.startHour,
			durationHours: input.durationHours,
			status: 'scheduled',
			billingStatus: 'ready',
			amount: input.amount,
			officeNotes: input.officeNotes.trim(),
			crewNotes: input.crewNotes.trim(),
			fieldNotes: [],
			checklist: preset.defaultChecklist.slice(0, 3).map((label, idx) => ({
				id: `${id}-chk-${idx}`,
				label,
				done: false
			})),
			equipmentIds: [],
			statusToken: jobNumber.toLowerCase(),
			createdAt: 'Just now'
		};
		this.jobs = [job, ...this.jobs];
		this.persist();
		this.showBanner(`Saved — ${job.jobNumber} added to the schedule`);
		return job;
	}

	updateJob(jobId: string, patch: Partial<Job>, bannerText = 'Saved — work order updated') {
		this.jobs = this.jobs.map((job) => {
			if (job.id !== jobId) return job;
			const updated = { ...job, ...patch };
			if (patch.status === 'in_progress' && !updated.startedAt) {
				updated.startedAt = new Date().toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
			}
			if (patch.status === 'done' && !updated.completedAt) {
				updated.completedAt = new Date().toLocaleTimeString([], {
					hour: 'numeric',
					minute: '2-digit'
				});
			}
			return updated;
		});
		// Sync equipment links if equipmentIds changed
		if (patch.equipmentIds) {
			const job = this.jobs.find((j) => j.id === jobId);
			if (job) {
				this.equipment = this.equipment.map((eq) => {
					if (patch.equipmentIds!.includes(eq.id)) {
						return {
							...eq,
							status: 'checked_out',
							assignedCrewId: job.crewId,
							assignedJobId: job.id,
							lastUpdated: 'Just now'
						};
					}
					if (eq.assignedJobId === job.id) {
						return {
							...eq,
							status: 'available',
							assignedCrewId: null,
							assignedJobId: null,
							lastUpdated: 'Just now'
						};
					}
					return eq;
				});
			}
		}
		this.persist();
		if (bannerText) this.showBanner(bannerText);
	}

	moveJob(jobId: string, crewId: string | null, startHour: number) {
		const clampedHour = Math.max(6, Math.min(17, startHour));
		this.jobs = this.jobs.map((job) =>
			job.id === jobId ? { ...job, crewId, startHour: clampedHour } : job
		);
		const crew = this.getCrew(crewId);
		this.persist();
		this.showBanner(
			crew
				? `Saved — moved job to ${crew.name} at ${formatHour(clampedHour)}`
				: 'Saved — moved job to Unassigned'
		);
	}

	autoAssignJobsForDate(date: string): number {
		const unassigned = this.jobs.filter(
			(j) => j.date === date && j.crewId === null && j.status !== 'cancelled'
		);
		if (unassigned.length === 0) {
			this.showBanner('All jobs for this day are already assigned');
			return 0;
		}

		let assignedCount = 0;
		const workingJobs = [...this.jobs];

		const findCrewPreference = (tradeTag: string): Crew[] => {
			const lower = tradeTag.toLowerCase();
			const matched = this.crews.filter(
				(c) =>
					c.specialty.toLowerCase().includes(lower) ||
					lower.includes(c.specialty.toLowerCase().split(' ')[0] ?? '') ||
					(lower.includes('floor') && c.id === 'crew-4') ||
					(lower.includes('carpet') && c.id === 'crew-4') ||
					(lower.includes('hvac') && c.id === 'crew-3') ||
					(lower.includes('plumb') && c.id === 'crew-2') ||
					(lower.includes('water') && c.id === 'crew-1') ||
					(lower.includes('drywall') && c.id === 'crew-1') ||
					(lower.includes('general') && c.id === 'crew-5')
			);
			const rest = this.crews.filter((c) => !matched.includes(c));
			return [...matched, ...rest];
		};

		const hasOverlap = (crewId: string, start: number, duration: number, skipJobId: string) => {
			const end = start + duration;
			const jobConflict = workingJobs.some((other) => {
				if (
					other.id === skipJobId ||
					other.date !== date ||
					other.crewId !== crewId ||
					other.status === 'cancelled'
				) {
					return false;
				}
				const otherEnd = other.startHour + other.durationHours;
				return start < otherEnd && end > other.startHour;
			});
			if (jobConflict) return true;
			return this.timeOff.some((block) => {
				if (block.date !== date || block.crewId !== crewId || block.memberName !== null) return false;
				const blockEnd = block.startHour + block.durationHours;
				return start < blockEnd && end > block.startHour;
			});
		};

		for (const job of unassigned) {
			const candidates = findCrewPreference(job.tradeTag);
			let placed = false;

			// Try preferred startHour first, then scan 7 AM .. 4 PM
			const hourOrder = [
				job.startHour,
				...Array.from({ length: 11 }, (_, i) => i + 7).filter((h) => h !== job.startHour)
			];

			for (const crew of candidates) {
				for (const hour of hourOrder) {
					if (hour + job.durationHours > 18) continue;
					if (!hasOverlap(crew.id, hour, job.durationHours, job.id)) {
						const idx = workingJobs.findIndex((j) => j.id === job.id);
						if (idx !== -1) {
							workingJobs[idx] = { ...workingJobs[idx]!, crewId: crew.id, startHour: hour };
							assignedCount += 1;
							placed = true;
							break;
						}
					}
				}
				if (placed) break;
			}
		}

		if (assignedCount > 0) {
			this.jobs = workingJobs;
			this.persist();
			const remaining = unassigned.length - assignedCount;
			this.showBanner(
				`Saved — assigned ${assignedCount} ${assignedCount === 1 ? 'job' : 'jobs'}${remaining ? `. ${remaining} still unassigned.` : ''}`,
				remaining ? 'warning' : 'success'
			);
		} else {
			this.showBanner('No open times. Choose another day or assign jobs by hand.', 'warning');
		}
		return assignedCount;
	}

	toggleChecklistItem(jobId: string, itemId: string) {
		this.jobs = this.jobs.map((job) => {
			if (job.id !== jobId) return job;
			return {
				...job,
				checklist: job.checklist.map((c) => (c.id === itemId ? { ...c, done: !c.done } : c))
			};
		});
		this.persist();
	}

	addFieldNote(jobId: string, note: string) {
		const trimmed = note.trim();
		if (!trimmed) return;
		const timeLabel = new Date().toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
		this.jobs = this.jobs.map((job) =>
			job.id === jobId ? { ...job, fieldNotes: [...job.fieldNotes, `${timeLabel} — ${trimmed}`] } : job
		);
		this.persist();
		this.showBanner('Saved — field note added to work order');
	}

	updatePropertyAccess(propertyId: string, gateCode: string, accessNotes: string) {
		this.properties = this.properties.map((p) =>
			p.id === propertyId ? { ...p, gateCode: gateCode.trim(), accessNotes: accessNotes.trim() } : p
		);
		this.persist();
		this.showBanner('Saved — property access notes updated');
	}

	createRequest(input: {
		customerName: string;
		customerPhone: string;
		customerEmail: string;
		street: string;
		city: string;
		zip: string;
		serviceType: string;
		preferredWindow: string;
		description: string;
		accessNotes: string;
	}): CustomerRequest {
		const id = `req-${Date.now()}`;
		const req: CustomerRequest = {
			id,
			customerName: input.customerName.trim(),
			customerPhone: input.customerPhone.trim(),
			customerEmail: input.customerEmail.trim(),
			street: input.street.trim(),
			city: input.city.trim() || 'Phoenix',
			zip: input.zip.trim() || '85016',
			serviceType: input.serviceType,
			preferredWindow: input.preferredWindow.trim() || 'Next available',
			description: input.description.trim(),
			accessNotes: input.accessNotes.trim(),
			status: 'new',
			receivedAt: 'Just now',
			linkedJobId: null,
			statusToken: id
		};
		this.requests = [req, ...this.requests];
		this.persist();
		return req;
	}

	putRequestOnBoard(requestId: string): Job | null {
		const req = this.requests.find((r) => r.id === requestId);
		if (!req || req.status !== 'new') return null;

		const job = this.createJob({
			title: `${req.serviceType} — ${req.customerName.split(' ')[0]}`,
			tradeTag: req.serviceType,
			address: req,
			crewId: null,
			date: DEMO_TODAY,
			startHour: 11,
			durationHours: 2,
			amount: 0,
			officeNotes: `From web request (${req.preferredWindow}). ${req.description}`,
			crewNotes: req.accessNotes || req.description
		});

		this.requests = this.requests.map((r) =>
			r.id === requestId
				? { ...r, status: 'on_board', linkedJobId: job.id, statusToken: job.statusToken }
				: r
		);
		this.persist();
		this.showBanner(`Saved — ${job.jobNumber} added to the schedule under Unassigned`);
		return job;
	}

	checkOutEquipment(equipmentId: string, crewId: string, jobId: string | null) {
		const crew = this.getCrew(crewId);
		this.equipment = this.equipment.map((eq) =>
			eq.id === equipmentId
				? {
						...eq,
						status: 'checked_out',
						assignedCrewId: crewId,
						assignedJobId: jobId,
						lastUpdated: 'Just now'
					}
				: eq
		);
		if (jobId) {
			this.jobs = this.jobs.map((j) =>
				j.id === jobId && !j.equipmentIds.includes(equipmentId)
					? { ...j, equipmentIds: [...j.equipmentIds, equipmentId] }
					: j
			);
		}
		this.persist();
		this.showBanner(`Saved — checked out to ${crew?.name ?? this.termSingular}`);
	}

	returnEquipment(equipmentId: string) {
		this.equipment = this.equipment.map((eq) =>
			eq.id === equipmentId
				? {
						...eq,
						status: 'available',
						assignedCrewId: null,
						assignedJobId: null,
						lastUpdated: 'Just now'
					}
				: eq
		);
		this.jobs = this.jobs.map((j) => ({
			...j,
			equipmentIds: j.equipmentIds.filter((id) => id !== equipmentId)
		}));
		this.persist();
		this.showBanner('Saved — equipment marked Available in shop');
	}

	setJobBillingStatus(jobId: string, billingStatus: BillingStatus) {
		this.jobs = this.jobs.map((j) => (j.id === jobId ? { ...j, billingStatus } : j));
		this.persist();
		this.showBanner(`Saved — billing status updated to ${billingLabel(billingStatus)}`);
	}

	saveSettings(next: ShopSettings) {
		const snapshot = $state.snapshot(next);
		snapshot.subdomain = normalizeSubdomain(snapshot.subdomain) || 'yourshop';
		this.tenants = this.tenants.map((t) => (t.tenantId === snapshot.tenantId ? snapshot : t));
		this.persist();
		this.showBanner(`Saved — ${tenantHostUrl(snapshot)} config updated`);
	}

	switchTenant(tenantId: string) {
		const target = this.tenantsById.get(tenantId);
		if (!target || target.tenantId === this.activeTenantId) return;
		this.activeTenantId = target.tenantId;
		this.persist();
		this.showBanner(`Switched tenant to ${tenantHostUrl(target)}`);
	}

	onboardTenant(input: Omit<ShopSettings, 'tenantId'>): ShopSettings {
		const baseSlug = normalizeSubdomain(input.subdomain || input.shopName) || 'newshop';
		let slug = baseSlug;
		let suffix = 2;
		while (this.tenants.some((t) => t.subdomain === slug)) {
			slug = `${baseSlug}-${suffix}`;
			suffix += 1;
		}
		const created: ShopSettings = {
			...$state.snapshot(input),
			tenantId: `tenant-${Date.now()}`,
			subdomain: slug
		};
		this.tenants = [...this.tenants, created];
		this.activeTenantId = created.tenantId;
		this.persist();
		this.showBanner(`Onboarded ${tenantHostUrl(created)} — active now`);
		return created;
	}

	applyTradePreset(presetId: TradePresetId) {
		const preset = TRADE_PRESETS[presetId];
		const updated: ShopSettings = {
			...this.settings,
			tradePreset: presetId,
			terminology: preset.defaultTerminology
		};
		this.tenants = this.tenants.map((t) => (t.tenantId === updated.tenantId ? updated : t));
		this.persist();
		this.showBanner(`Saved — switched trade preset to ${preset.label}`);
	}

	resetDemoData() {
		const fresh = cloneSeed();
		this.tenants = fresh.tenants;
		this.activeTenantId = fresh.activeTenantId;
		this.crews = fresh.crews;
		this.properties = fresh.properties;
		this.jobs = fresh.jobs;
		this.requests = fresh.requests;
		this.equipment = fresh.equipment;
		this.timeOff = fresh.timeOff;
		this.selectedDate = DEMO_TODAY;
		this.activeJobId = null;
		if (isBrowser) localStorage.removeItem(STORAGE_KEY);
		this.showBanner('Sample tenants, jobs, and settings restored');
	}
}

export const demo = new DemoStore();

export {
	billingLabel,
	formatCompactWindow,
	formatCurrency,
	formatHour,
	formatWindow,
	STATUS_META,
	STATUS_TONE
};
