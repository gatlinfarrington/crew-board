import { BRAND } from '#lib/config/brand.ts';
import type { BrandAccentId, ShopSettings, TenantFeatures, TenantPlan } from '#lib/types/fsm.ts';

export interface BrandAccentTheme {
	id: BrandAccentId;
	label: string;
	brand: string;
	hover: string;
	soft: string;
	border: string;
}

// Curated WCAG-AA light-mode brand accents applied dynamically via :root / shell CSS tokens
export const BRAND_ACCENTS: Record<BrandAccentId, BrandAccentTheme> = {
	burgundy: {
		id: 'burgundy',
		label: 'Oxblood',
		brand: '#7c1d3a',
		hover: '#61142c',
		soft: '#faf0f3',
		border: '#ebd1da'
	},
	cobalt: {
		id: 'cobalt',
		label: 'Cobalt',
		brand: '#1d4ed8',
		hover: '#1e40af',
		soft: '#eff6ff',
		border: '#bfdbfe'
	},
	forest: {
		id: 'forest',
		label: 'Forest',
		brand: '#166534',
		hover: '#14532d',
		soft: '#f0fdf4',
		border: '#bbf7d0'
	},
	slate: {
		id: 'slate',
		label: 'Slate',
		brand: '#334155',
		hover: '#1e293b',
		soft: '#f1f5f9',
		border: '#cbd5e1'
	},
	terracotta: {
		id: 'terracotta',
		label: 'Terracotta',
		brand: '#9a3412',
		hover: '#7c2d12',
		soft: '#fff7ed',
		border: '#fed7aa'
	}
};

export const BRAND_ACCENT_LIST: BrandAccentTheme[] = Object.values(BRAND_ACCENTS);

export const PLAN_LABELS: Record<TenantPlan, string> = {
	starter: 'Starter',
	growth: 'Growth',
	enterprise: 'Enterprise'
};

export const DEFAULT_FEATURES: TenantFeatures = {
	dispatchMap: true,
	weekView: true,
	monthView: true,
	timeOff: true,
	autoAssign: true,
	printSheets: true,
	mobileCrewApp: true,
	customerLiveStatus: true,
	csvExport: true
};

export const FEATURE_CATALOG: Array<{
	key: keyof TenantFeatures;
	label: string;
	description: string;
}> = [
	{
		key: 'dispatchMap',
		label: 'Live dispatch map',
		description: 'Interactive Leaflet street map with crew routes and nearest-crew assignment.'
	},
	{
		key: 'weekView',
		label: 'Week schedule view',
		description: 'Multi-day grid showing upcoming jobs across the week.'
	},
	{
		key: 'monthView',
		label: 'Month calendar view',
		description: 'Full-month calendar overview with click-to-jump day view.'
	},
	{
		key: 'timeOff',
		label: 'Crew time-off blocks',
		description: 'Schedule PTO and appointments directly on crew columns.'
	},
	{
		key: 'autoAssign',
		label: 'One-click auto-assign',
		description: 'Automatically slot unassigned jobs onto open crews.'
	},
	{
		key: 'printSheets',
		label: 'Printable B&W crew sheets',
		description: 'Clean morning clipboard sheets formatted for laser printers.'
	},
	{
		key: 'mobileCrewApp',
		label: 'Mobile field view',
		description: 'Phone-first checklist, directions, and status updates for field techs.'
	},
	{
		key: 'customerLiveStatus',
		label: 'Customer live status link',
		description: 'Shareable read-only job progress page for homeowners and property managers.'
	},
	{
		key: 'csvExport',
		label: 'Bookkeeper CSV export',
		description: 'Download completed jobs from Billing for QuickBooks or payroll.'
	}
];

export const INITIAL_TENANTS: ShopSettings[] = [
	{
		tenantId: 'tenant-sonoranridge',
		shopName: 'Sonoran Ridge Property Services',
		subdomain: 'sonoranridge',
		cityRegion: 'Phoenix Metro, AZ',
		plan: 'enterprise',
		brandAccent: 'burgundy',
		tradePreset: 'restoration_carpet',
		terminology: 'Crew',
		modules: {
			requests: true,
			equipment: true,
			billing: true
		},
		features: { ...DEFAULT_FEATURES },
		printFields: {
			showCustomerPhone: true,
			showGateNotes: true,
			showChecklist: true,
			showEquipment: true,
			showSignatureBox: true
		}
	},
	{
		tenantId: 'tenant-desertair',
		shopName: 'Desert Air Mechanical',
		subdomain: 'desertair',
		cityRegion: 'Scottsdale & East Valley, AZ',
		plan: 'growth',
		brandAccent: 'cobalt',
		tradePreset: 'hvac_plumbing',
		terminology: 'Tech',
		modules: {
			requests: true,
			equipment: false,
			billing: true
		},
		features: {
			dispatchMap: true,
			weekView: true,
			monthView: true,
			timeOff: true,
			autoAssign: true,
			printSheets: false,
			mobileCrewApp: true,
			customerLiveStatus: true,
			csvExport: true
		},
		printFields: {
			showCustomerPhone: true,
			showGateNotes: true,
			showChecklist: true,
			showEquipment: false,
			showSignatureBox: false
		}
	},
	{
		tenantId: 'tenant-canyonclean',
		shopName: 'Canyon Floor & Carpet Care',
		subdomain: 'canyonclean',
		cityRegion: 'Tempe & Chandler, AZ',
		plan: 'starter',
		brandAccent: 'forest',
		tradePreset: 'restoration_carpet',
		terminology: 'Truck',
		modules: {
			requests: true,
			equipment: false,
			billing: false
		},
		features: {
			dispatchMap: true,
			weekView: true,
			monthView: false,
			timeOff: false,
			autoAssign: false,
			printSheets: true,
			mobileCrewApp: false,
			customerLiveStatus: false,
			csvExport: false
		},
		printFields: {
			showCustomerPhone: true,
			showGateNotes: true,
			showChecklist: false,
			showEquipment: false,
			showSignatureBox: true
		}
	}
];

export function tenantHostUrl(tenant: Pick<ShopSettings, 'subdomain' | 'customDomain'>): string {
	if (tenant.customDomain?.trim()) return tenant.customDomain.trim().toLowerCase();
	return `${tenant.subdomain.toLowerCase() || 'yourshop'}.${BRAND.domain}`;
}

export function normalizeSubdomain(raw: string): string {
	return raw
		.toLowerCase()
		.replace(/[^a-z0-9-]+/g, '-')
		.replace(/^-+|-+$/g, '')
		.slice(0, 32);
}

/**
 * Resolves a tenant slug from:
 *  1) `?tenant=<slug>` query param (handy in demos & staging)
 *  2) `<slug>.crewboard.com` or `<slug>.localhost` hostnames (production wildcard subdomain routing)
 */
export function resolveTenantSlugFromLocation(hostname: string, search: string): string | null {
	const params = new URLSearchParams(search);
	const fromQuery = params.get('tenant')?.trim().toLowerCase();
	if (fromQuery) return fromQuery;

	const host = hostname.toLowerCase();
	if (host.endsWith('.localhost')) {
		const slug = host.slice(0, -'.localhost'.length);
		return slug && slug !== 'www' ? slug : null;
	}
	const rootSuffix = `.${BRAND.domain}`;
	if (host.endsWith(rootSuffix)) {
		const slug = host.slice(0, -rootSuffix.length);
		return slug && slug !== 'www' && slug !== 'app' ? slug : null;
	}
	return null;
}

export function countEnabledCapabilities(tenant: ShopSettings): { enabled: number; total: number } {
	const moduleValues = Object.values(tenant.modules);
	const featureValues = Object.values(tenant.features);
	const all = [...moduleValues, ...featureValues];
	return {
		enabled: all.filter(Boolean).length,
		total: all.length
	};
}

export function tenantThemeStyle(accentId: BrandAccentId): string {
	const theme = BRAND_ACCENTS[accentId] ?? BRAND_ACCENTS.burgundy;
	return [
		`--color-brand: ${theme.brand}`,
		`--color-brand-hover: ${theme.hover}`,
		`--color-brand-soft: ${theme.soft}`,
		`--color-brand-border: ${theme.border}`
	].join('; ');
}
