import type { BillingStatus, JobStatus } from '#lib/types/fsm.ts';

const jobDate = new Intl.DateTimeFormat('en-US', {
	weekday: 'short',
	month: 'short',
	day: 'numeric',
	year: 'numeric'
});

export function formatJobDate(iso: string): string {
	return jobDate.format(new Date(`${iso}T12:00:00`));
}

export function formatHour(hour: number): string {
	const suffix = hour >= 12 ? 'PM' : 'AM';
	const normalized = Math.floor(hour) % 12 || 12;
	const minutes = Math.round((hour % 1) * 60);
	return `${normalized}:${String(minutes).padStart(2, '0')} ${suffix}`;
}

export function formatWindow(startHour: number, durationHours: number): string {
	return `${formatHour(startHour)} – ${formatHour(startHour + durationHours)}`;
}

export function formatCompactWindow(startHour: number, durationHours: number): string {
	const fmt = (h: number) => formatHour(h).replace(':00', '').replace(' AM', 'a').replace(' PM', 'p');
	return `${fmt(startHour)}–${fmt(startHour + durationHours)}`;
}

const currency = new Intl.NumberFormat('en-US', {
	style: 'currency',
	currency: 'USD',
	maximumFractionDigits: 0
});

export function formatCurrency(amount: number): string {
	return currency.format(amount);
}

export function billingLabel(status: BillingStatus): string {
	if (status === 'ready') return 'Ready to bill';
	if (status === 'invoiced') return 'Invoiced';
	return 'Paid';
}

export const STATUS_META: Record<
	JobStatus,
	{ label: string; bg: string; text: string; border: string; dot: string }
> = {
	scheduled: {
		label: 'Scheduled',
		bg: 'bg-blue-50',
		text: 'text-blue-700',
		border: 'border-blue-200',
		dot: 'bg-blue-600'
	},
	in_progress: {
		label: 'In progress',
		bg: 'bg-amber-50',
		text: 'text-amber-800',
		border: 'border-amber-200',
		dot: 'bg-amber-500'
	},
	done: {
		label: 'Done',
		bg: 'bg-emerald-50',
		text: 'text-emerald-800',
		border: 'border-emerald-200',
		dot: 'bg-emerald-600'
	},
	needs_attention: {
		label: 'Needs attention',
		bg: 'bg-red-50',
		text: 'text-danger',
		border: 'border-red-200',
		dot: 'bg-danger'
	},
	cancelled: {
		label: 'Cancelled',
		bg: 'bg-bg',
		text: 'text-muted',
		border: 'border-border',
		dot: 'bg-muted'
	}
};

export const STATUS_TONE: Record<JobStatus, 'blue' | 'amber' | 'green' | 'red' | 'neutral'> = {
	scheduled: 'blue',
	in_progress: 'amber',
	done: 'green',
	needs_attention: 'red',
	cancelled: 'neutral'
};
