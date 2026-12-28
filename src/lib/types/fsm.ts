export type JobStatus = 'scheduled' | 'in_progress' | 'done' | 'needs_attention' | 'cancelled';

export interface TimeOffBlock {
	id: string;
	crewId: string;
	memberName: string | null; // null = entire crew unavailable
	date: string; // YYYY-MM-DD
	startHour: number; // 6..17
	durationHours: number; // 1..12
	reason: string;
}

export type BillingStatus = 'ready' | 'invoiced' | 'paid';

export type RequestStatus = 'new' | 'on_board';

export type EquipmentStatus = 'available' | 'checked_out';

export type TradePresetId = 'general_contracting' | 'restoration_carpet' | 'hvac_plumbing';

export type TerminologyTerm = 'Crew' | 'Tech' | 'Truck';

export interface Crew {
	id: string;
	name: string;
	lead: string;
	members: string[];
	truckNumber: string;
	specialty: string;
	phone: string;
	colorAccent: string;
}

export interface PropertyAddress {
	id: string;
	street: string;
	city: string;
	state: string;
	zip: string;
	customerName: string;
	customerPhone: string;
	customerEmail: string;
	propertyType: 'Residential' | 'Commercial' | 'HOA / Multi-Unit';
	gateCode: string;
	accessNotes: string;
	lat?: number;
	lng?: number;
}

export interface ChecklistItem {
	id: string;
	label: string;
	done: boolean;
}

export interface Job {
	id: string;
	jobNumber: string;
	title: string;
	tradeTag: string;
	propertyId: string;
	crewId: string | null; // null = Unassigned
	date: string; // YYYY-MM-DD
	startHour: number; // 6..17 (24h integer or half-hour, e.g., 7, 9, 13)
	durationHours: number; // 1..6
	status: JobStatus;
	billingStatus: BillingStatus;
	amount: number;
	officeNotes: string;
	crewNotes: string;
	fieldNotes: string[];
	checklist: ChecklistItem[];
	equipmentIds: string[];
	statusToken: string;
	createdAt: string;
	startedAt?: string;
	completedAt?: string;
}

export interface CustomerRequest {
	id: string;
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
	status: RequestStatus;
	receivedAt: string;
	linkedJobId: string | null;
	statusToken: string;
}

export interface EquipmentItem {
	id: string;
	name: string;
	assetTag: string;
	category: 'Trailer' | 'Power' | 'Drying' | 'Floor Care' | 'Diagnostics';
	status: EquipmentStatus;
	assignedCrewId: string | null;
	assignedJobId: string | null;
	lastUpdated: string;
	notes: string;
}

export interface PrintSheetFields {
	showCustomerPhone: boolean;
	showGateNotes: boolean;
	showChecklist: boolean;
	showEquipment: boolean;
	showSignatureBox: boolean;
}

export type BrandAccentId = 'burgundy' | 'cobalt' | 'forest' | 'slate' | 'terracotta';

export type TenantPlan = 'starter' | 'growth' | 'enterprise';

export interface EnabledModules {
	requests: boolean;
	equipment: boolean;
	billing: boolean;
}

export interface TenantFeatures {
	dispatchMap: boolean;
	weekView: boolean;
	monthView: boolean;
	timeOff: boolean;
	autoAssign: boolean;
	printSheets: boolean;
	mobileCrewApp: boolean;
	customerLiveStatus: boolean;
	csvExport: boolean;
}

export interface ShopSettings {
	tenantId: string;
	shopName: string;
	subdomain: string;
	customDomain?: string;
	cityRegion: string;
	plan: TenantPlan;
	brandAccent: BrandAccentId;
	tradePreset: TradePresetId;
	terminology: TerminologyTerm;
	modules: EnabledModules;
	features: TenantFeatures;
	printFields: PrintSheetFields;
}

export type TenantConfig = ShopSettings;

export interface TradePresetConfig {
	id: TradePresetId;
	label: string;
	description: string;
	defaultTerminology: TerminologyTerm;
	sampleJobTypes: string[];
	defaultChecklist: string[];
}
