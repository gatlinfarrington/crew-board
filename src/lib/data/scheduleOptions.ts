import { DEMO_DATES } from '#lib/data/seed.ts';
import type { Crew } from '#lib/types/fsm.ts';
import { formatHour, formatJobDate } from '#lib/utils/format.ts';

export function crewOptions(crews: Crew[]) {
	return crews.map(crew => ({
		value: crew.id,
		label: crew.name,
		detail: `${crew.lead} · ${crew.truckNumber}`
	}));
}

export function dateOptions(current?: string, compact = false) {
	const options: { value: string; label: string; short?: string }[] = DEMO_DATES.map(day => ({
		value: day.iso,
		label: day.label,
		short: compact ? day.short : undefined
	}));
	if (current && !options.some(option => option.value === current)) {
		options.push({ value: current, label: formatJobDate(current) });
	}
	return options;
}

function including(values: number[], extra?: number) {
	return extra !== undefined && !values.includes(extra) ? [...values, extra].sort((a,b) => a - b) : values;
}

export function hourOptions(current?: number) {
	return including(Array.from({ length: 12 }, (_, i) => i + 6), current)
		.map(value => ({ value, label: formatHour(value) }));
}

export function durationOptions(current?: number) {
	return including([1, 2, 3, 4, 5, 6], current)
		.map(value => ({ value, label: `${value} ${value === 1 ? 'hour' : 'hours'}` }));
}
