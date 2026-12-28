import { DEMO_DATES, DEMO_TODAY } from '#lib/data/seed.ts';

export type BillingTimeframe = 'week' | 'month' | '30d';

export interface BillingRange {
	id: BillingTimeframe;
	label: string;
	slug: string;
	start: string;
	end: string;
	subtitle: string;
}

export const BILLING_TIMEFRAMES: { id: BillingTimeframe; label: string }[] = [
	{ id: 'week', label: 'This Week' },
	{ id: 'month', label: 'This Month' },
	{ id: '30d', label: 'Last 30 Days' }
];

function shiftIso(baseIso: string, deltaDays: number): string {
	const d = new Date(`${baseIso}T12:00:00`);
	d.setDate(d.getDate() + deltaDays);
	return d.toISOString().slice(0, 10);
}

export function getBillingRange(timeframe: BillingTimeframe): BillingRange {
	if (timeframe === 'week') {
		return {
			id: 'week',
			label: 'This Week',
			slug: 'this-week',
			start: DEMO_DATES[0]!.iso,
			end: DEMO_DATES.at(-1)!.iso,
			subtitle: 'Mon Dec 28 – Fri Jan 1'
		};
	}
	if (timeframe === 'month') {
		return {
			id: 'month',
			label: 'This Month',
			slug: 'dec-2026',
			start: '2026-12-01',
			end: '2026-12-31',
			subtitle: 'December 2026'
		};
	}
	return {
		id: '30d',
		label: 'Last 30 Days',
		slug: 'last-30-days',
		start: shiftIso(DEMO_TODAY, -29),
		end: DEMO_DATES.at(-1)!.iso,
		subtitle: 'Rolling 30-day window'
	};
}
