<script lang="ts">
	import { demo } from '#lib/stores/demo.svelte.ts';
	import type { Job } from '#lib/types/fsm.ts';
	import { formatCurrency, formatHour, STATUS_META } from '#lib/utils/format.ts';
	import { Wrench } from '@lucide/svelte';
	import StatusPill from '#lib/components/StatusPill.svelte';

	let {
		job,
		conflict,
		agenda = false,
		compact = false,
		ondragstart,
		ondragend
	}: {
		job: Job;
		conflict: boolean;
		agenda?: boolean;
		compact?: boolean;
		ondragstart?: (event: DragEvent) => void;
		ondragend?: () => void;
	} = $props();

	const clock = (hour: number) => formatHour(hour).replace(':00', '');

	let property = $derived(demo.getProperty(job.propertyId));
	let crew = $derived(demo.getCrew(job.crewId)?.name ?? 'Unassigned');
	let status = $derived(STATUS_META[job.status]);
	let time = $derived(`${clock(job.startHour)} – ${clock(job.startHour + job.durationHours)}`);
</script>

<button
	type="button"
	draggable={!!ondragstart}
	{ondragstart}
	{ondragend}
	onclick={() => demo.openJobDrawer(job.id)}
	title="{job.title} · {property?.street} · {time} · {job.jobNumber} · {crew}"
	class="flex w-full min-w-0 scroll-mt-28 flex-col items-start rounded-xl border text-left leading-snug
		[overflow-wrap:anywhere] hover:ring-1 hover:ring-brand focus-visible:outline-2 focus-visible:outline-brand
		{agenda ? 'gap-1.5 p-3.5' : compact ? 'gap-0.5 px-2 py-1.5' : 'gap-1 px-2.5 py-2'}
		{ondragstart ? 'grow cursor-grab active:cursor-grabbing' : 'cursor-pointer'}
		{!job.crewId && !agenda ? 'border-border bg-surface shadow-2xs' : `border-transparent ${status.bg}`}"
>
	<span class="flex w-full flex-wrap items-baseline justify-between gap-x-2 gap-y-1 text-sm font-semibold">
		<span class="tabular-nums">{compact ? clock(job.startHour) : time}</span>
		{#if compact}<StatusPill status={job.status} compact />{/if}
		{#if agenda}
			<span class={job.crewId ? 'text-muted' : 'text-brand'}>{crew}</span>
		{:else}
			<span class="sr-only">{crew}</span>
		{/if}
	</span>
	<span class="font-bold text-ink {agenda ? 'text-base' : compact ? 'line-clamp-2 text-sm' : 'text-[15px]'}">{job.title}</span>
	{#if property && !compact}
		<span class="text-muted {agenda ? 'text-[15px]' : 'text-sm'}">
			{property.street}{#if agenda || !job.crewId}, {property.city}{/if}
		</span>
	{/if}
	{#if conflict}
		<span class="text-sm font-bold text-danger">Time conflict</span>
	{/if}
	{#if !compact}
		<span class="flex w-full flex-wrap items-center justify-between gap-x-2 gap-y-1 pt-1 text-[13px] font-semibold">
			<StatusPill status={job.status} compact />
			{#if !job.crewId}
				<span>{formatCurrency(job.amount)}</span>
			{:else if job.equipmentIds.length}
				<span class="inline-flex items-center gap-1 text-muted">
					<Wrench class="size-3.5" aria-hidden="true" />
					{job.equipmentIds.length}<span class="sr-only"> equipment items</span>
				</span>
			{/if}
		</span>
	{/if}
</button>
