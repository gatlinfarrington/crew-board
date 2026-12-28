<script lang="ts">
	import ScheduleJob from './ScheduleJob.svelte';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import type { EquipmentItem, Job, TimeOffBlock } from '#lib/types/fsm.ts';
	import { formatCompactWindow, formatHour } from '#lib/utils/format.ts';
	import { CalendarOff, Sparkles, Wrench, X } from '@lucide/svelte';

	let {
		jobs,
		conflicts,
		timeOff,
		totalUnassigned,
		hasFilter = false,
		onAutoAssign
	}: {
		jobs: Job[];
		conflicts: Set<string>;
		timeOff: TimeOffBlock[];
		totalUnassigned: number;
		hasFilter?: boolean;
		onAutoAssign: () => void;
	} = $props();

	const firstHour = 6;
	const hours = Array.from({ length: 12 }, (_, i) => firstHour + i);
	let unassigned = $derived(jobs.filter((job) => !job.crewId));

	function equipmentBadgeLabel(items: EquipmentItem[]): string {
		if (items.length === 0) return '';
		const shorten = (name: string) => {
			const lower = name.toLowerCase();
			if (lower.includes('dehumidifier')) return 'Dehumidifier';
			if (lower.includes('air mover')) return 'Air mover';
			if (lower.includes('extractor')) return 'Extractor';
			if (lower.includes('trailer')) return 'Trailer';
			if (lower.includes('generator')) return 'Generator';
			if (lower.includes('thermal') || lower.includes('camera')) return 'Thermal cam';
			return name.split(' ').slice(-1)[0] ?? name;
		};
		const labels = items.map((e) => shorten(e.name));
		const unique = [...new Set(labels)];
		if (unique.length === 1) {
			const word = unique[0]!;
			return `${items.length} out · ${items.length > 1 ? `${word}s` : word}`;
		}
		return `${items.length} out · ${unique[0]} +${items.length - 1}`;
	}

	// Stack starts in the same hour. Each stack can span empty hours but never
	// the next start; CSS grid grows the rows to fit the actual card content.
	function blocksFor(crewId: string) {
		const blocks: { start: number; end: number; jobs: Job[] }[] = [];
		for (const job of jobs) {
			if (job.crewId !== crewId) continue;
			const start = Math.floor(job.startHour);
			const end = Math.min(firstHour + hours.length, Math.ceil(job.startHour + job.durationHours));
			const last = blocks.at(-1);
			if (last && last.start === start) {
				last.jobs.push(job);
				last.end = Math.max(last.end, end);
			} else {
				if (last) last.end = Math.min(last.end, start);
				blocks.push({ start, end, jobs: [job] });
			}
		}
		return blocks;
	}

	let columns = $derived(
		demo.crews.map((crew) => {
			const blocks = blocksFor(crew.id);
			const [name, specialty] = crew.name.split(/\s+\((.+)\)$/);
			const members = crew.members.map((person) => person.split(' ')[0]).join(' & ');
			const checkedOut = demo.modules.equipment ? demo.getCheckedOutEquipmentForCrew(crew.id) : [];
			const crewTimeOff = timeOff.filter((block) => block.crewId === crew.id);
			return {
				crew,
				name,
				specialty,
				members,
				blocks,
				checkedOut,
				equipmentPill: equipmentBadgeLabel(checkedOut),
				crewTimeOff,
				count: blocks.reduce((sum, block) => sum + block.jobs.length, 0)
			};
		})
	);

	let dragged = $state<Job | null>(null);
	let target = $state<{ crewId: string | null; hour?: number } | null>(null);

	function startDrag(event: DragEvent, job: Job) {
		dragged = job;
		event.dataTransfer?.setData('text/plain', job.id);
		if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
	}

	function endDrag() {
		dragged = null;
		target = null;
	}

	function dragOver(event: DragEvent, crewId: string | null, hour?: number) {
		if (!dragged) return;
		event.preventDefault();
		if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
		if (target?.crewId !== crewId || target?.hour !== hour) target = { crewId, hour };
	}

	function drop(event: DragEvent, crewId: string | null, hour?: number) {
		if (!dragged) return;
		event.preventDefault();
		demo.moveJob(dragged.id, crewId, hour ?? dragged.startHour);
		endDrag();
	}
</script>

{#snippet jobButton(job: Job)}
	<ScheduleJob
		{job}
		conflict={conflicts.has(job.id)}
		ondragstart={(event) => startDrag(event, job)}
		ondragend={endDrag}
	/>
{/snippet}

<div class="flex items-start gap-4">
	<!-- Visually Distinct Left Unassigned Rail (outside hourly time-slot rows) -->
	<aside
		aria-label="Unassigned jobs queue"
		ondragover={(event) => dragOver(event, null)}
		ondrop={(event) => drop(event, null)}
		class="unassigned-rail w-[250px] shrink-0 overflow-clip rounded-2xl border transition-colors xl:w-[266px]
			{target?.crewId === null
				? 'border-brand bg-brand-soft ring-2 ring-brand/40'
				: 'border-brand-border bg-brand-soft/40'}"
	>
		<header class="border-b border-brand-border bg-brand-soft px-3.5 py-3">
			<div class="flex items-center justify-between gap-2">
				<div class="flex items-center gap-2">
					<h2 class="font-bold text-brand">Unassigned</h2>
					<span class="rounded-full bg-brand px-2 py-0.5 text-xs font-bold text-white tabular-nums">
						{unassigned.length}
					</span>
				</div>
			</div>
			<p class="mt-0.5 text-xs text-muted">
				Drag onto any {demo.termSingular.toLowerCase()} slot.
			</p>
			{#if totalUnassigned > 0 && demo.features.autoAssign}
				<button
					type="button"
					onclick={onAutoAssign}
					class="cb-btn cb-btn-primary cb-btn-sm mt-2.5 w-full"
				>
					<Sparkles class="size-3.5" aria-hidden="true" />
					<span>Auto-assign{hasFilter ? ' all' : ''} ({totalUnassigned})</span>
				</button>
			{/if}
		</header>

		<div class="space-y-2 p-2.5">
			{#each unassigned as job (job.id)}
				{@render jobButton(job)}
			{:else}
				<p class="rounded-xl border border-dashed border-brand-border/80 bg-surface/75 px-3 py-5 text-center text-sm text-muted">
					{dragged ? 'Drop here to unassign' : 'All jobs assigned for today'}
				</p>
			{/each}
		</div>
	</aside>

	<!-- Hourly Time-Slot Dispatch Grid (Time + Crew Columns Only) -->
	<div
		class="cb-card grid min-w-0 flex-1 overflow-clip"
		style:grid-template-columns="74px repeat({columns.length}, minmax(0, 1fr))"
		style:grid-template-rows="auto repeat({hours.length}, minmax(60px, auto))"
	>
		<div class="column-heading flex items-center justify-center bg-surface text-sm font-semibold text-muted">
			Time
		</div>

		{#each columns as { crew, name, specialty, members, count, checkedOut, equipmentPill } (crew.id)}
			<div class="column-heading border-l border-border bg-surface px-3 py-3 wrap-anywhere">
				<div class="flex items-baseline justify-between gap-2">
					<h2 class="font-bold">{name}</h2>
					<span class="rounded-full bg-bg px-2 text-sm font-semibold text-muted tabular-nums">
						{count}<span class="sr-only"> jobs</span>
					</span>
				</div>
				{#if specialty}<p class="text-sm font-medium">{specialty}</p>{/if}
				<p class="mt-0.5 text-xs text-muted" title="{crew.members.join(' & ')} · {crew.truckNumber}">
					{members}
				</p>
				{#if equipmentPill}
					<a
						href="/demo/equipment"
						title={checkedOut.map((e) => `${e.assetTag}: ${e.name}`).join(', ')}
						class="mt-2 inline-flex max-w-full items-center gap-1 rounded-full border border-amber-200 bg-amber-50 px-2 py-0.5 text-[11px] font-semibold text-amber-800 hover:border-amber-300 hover:bg-amber-100"
					>
						<Wrench class="size-3 shrink-0" aria-hidden="true" />
						<span class="truncate">{equipmentPill}</span>
					</a>
				{/if}
			</div>
		{/each}

		{#each hours as hour, i (hour)}
			<div
				class="border-t border-border bg-bg/50 pt-3 text-center text-[13px] font-semibold text-muted tabular-nums"
				style:grid-column="1"
				style:grid-row={i + 2}
			>
				{formatHour(hour)}
			</div>
		{/each}

		{#each columns as { crew, blocks, crewTimeOff }, index (crew.id)}
			{#each hours as hour, row (hour)}
				{const active = $derived(target?.crewId === crew.id && target?.hour === hour)}
				<div
					role="group"
					aria-label="{crew.name} at {formatHour(hour)}"
					ondragover={(event) => dragOver(event, crew.id, hour)}
					ondragleave={() => {
						if (active) target = null;
					}}
					ondrop={(event) => drop(event, crew.id, hour)}
					style:grid-column={index + 2}
					style:grid-row={row + 2}
					class="border-t border-l border-border {active
						? 'relative z-10 bg-brand-soft ring-2 ring-brand ring-inset'
						: ''}"
				>
					{#if active}
						<span class="pointer-events-none absolute inset-0 px-3 py-2 text-sm font-bold text-brand">
							<span class="block truncate">{crew.name}</span>
							{formatHour(hour)}
						</span>
					{/if}
				</div>
			{/each}

			{#each crewTimeOff as block (block.id)}
				{const startRow = $derived(Math.max(0, Math.floor(block.startHour) - firstHour) + 2)}
				{const spanRows = $derived(
					Math.max(1, Math.min(firstHour + hours.length, Math.ceil(block.startHour + block.durationHours)) - Math.max(firstHour, Math.floor(block.startHour)))
				)}
				<div
					style:grid-column={index + 2}
					style:grid-row="{startRow} / span {spanRows}"
					class="z-[5] p-1.5 {dragged ? 'pointer-events-none opacity-50' : ''}"
				>
					<div
						class="time-off-block flex h-full flex-col justify-between rounded-xl border border-dashed border-line bg-bg/95 p-2.5 text-muted"
					>
						<div>
							<div class="flex items-start justify-between gap-1">
								<span class="inline-flex items-center gap-1 text-xs font-bold tracking-wide text-ink/80 uppercase">
									<CalendarOff class="size-3.5 shrink-0" aria-hidden="true" />
									Time off
								</span>
								<button
									type="button"
									onclick={() => demo.removeTimeOff(block.id)}
									aria-label="Remove time off for {block.memberName ?? crew.name}"
									class="inline-flex items-center gap-0.5 rounded-md px-1.5 py-0.5 text-[11px] font-semibold text-muted hover:bg-surface hover:text-ink"
								>
									<X class="size-3" aria-hidden="true" />
									<span>Remove</span>
								</button>
							</div>
							<p class="mt-1 text-sm font-semibold text-ink">
								{block.memberName ?? `Whole ${demo.termSingular.toLowerCase()}`}
							</p>
							<p class="text-xs text-muted">{block.reason}</p>
						</div>
						<p class="mt-1.5 text-[11px] font-semibold tabular-nums">
							{block.durationHours >= 12
								? 'All day'
								: formatCompactWindow(block.startHour, block.durationHours)}
						</p>
					</div>
				</div>
			{/each}

			{#each blocks as block (block.start)}
				<div
					style:grid-column={index + 2}
					style:grid-row="{block.start - firstHour + 2} / span {block.end - block.start}"
					class="z-10 flex flex-col gap-1.5 p-1.5 {dragged ? 'pointer-events-none opacity-50' : ''}"
				>
					{#each block.jobs as job (job.id)}
						{@render jobButton(job)}
					{/each}
				</div>
			{/each}
		{/each}
	</div>
</div>

<style>
	@media (min-height: 38rem) {
		.column-heading {
			position: sticky;
			top: 5.5rem;
			z-index: 15;
			box-shadow: 0 1px var(--color-border);
		}
		.unassigned-rail {
			position: sticky;
			top: 5.5rem;
		}
	}

	.time-off-block {
		background-image: repeating-linear-gradient(
			-45deg,
			transparent,
			transparent 8px,
			color-mix(in srgb, var(--color-border) 55%, transparent) 8px,
			color-mix(in srgb, var(--color-border) 55%, transparent) 16px
		);
	}
</style>
