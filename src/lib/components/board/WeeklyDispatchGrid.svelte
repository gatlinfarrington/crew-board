<script lang="ts">
	import ScheduleJob from './ScheduleJob.svelte';
	import { DEMO_DATES } from '#lib/data/seed.ts';
	import { demo } from '#lib/stores/demo.svelte.ts';
	import type { Job } from '#lib/types/fsm.ts';
	import { ChevronRight } from '@lucide/svelte';

	let {
		byDate,
		conflicts,
		onSelectDate
	}: {
		byDate: Map<string, Job[]>;
		conflicts: Set<string>;
		onSelectDate: (iso: string) => void;
	} = $props();

	let hasUnassigned = $derived(DEMO_DATES.some(date => byDate.get(date.iso)?.some(job => !job.crewId)));
	let rows = $derived(hasUnassigned ? [null, ...demo.crews] : demo.crews);
</script>

<div class="cb-card overflow-clip">
	<table class="w-full table-fixed text-left [overflow-wrap:anywhere]">
		<caption class="sr-only">Weekly schedule by {demo.termSingular.toLowerCase()}</caption>
		<thead class="sticky top-22 z-10 bg-surface">
			<tr>
				<th scope="col" class="w-[150px] bg-surface px-3 py-3 text-sm font-semibold text-muted">
					{demo.termSingular}
				</th>
				{#each DEMO_DATES as date (date.iso)}
					<th scope="col" class="border-l border-border">
						<button
							type="button"
							aria-label="View schedule for {date.label}"
							onclick={() => onSelectDate(date.iso)}
							class="flex min-h-14 w-full cursor-pointer items-center justify-between gap-1 px-3 py-3 text-left font-bold hover:bg-brand-soft hover:text-brand focus-visible:-outline-offset-2
								{demo.selectedDate === date.iso ? 'bg-brand-soft text-brand' : ''}"
						>
							{date.short}
							<ChevronRight class="size-4 shrink-0" aria-hidden="true" />
						</button>
					</th>
				{/each}
			</tr>
		</thead>
		<tbody>
			{#each rows as crew (crew?.id ?? 'unassigned')}
				<tr class="border-t border-border align-top">
					<th scope="row" class="p-3 font-bold {crew ? 'bg-bg/50' : 'bg-brand-soft text-brand'}">
						{#if crew}
							{crew.name}
							<span class="mt-1 block text-sm font-normal text-muted">{crew.members.join(' & ')}</span>
							<span class="mt-1 block text-sm font-medium text-muted">{crew.truckNumber}</span>
						{:else}
							Unassigned
						{/if}
					</th>
					{#each DEMO_DATES as date (date.iso)}
						{const cellJobs = $derived(byDate.get(date.iso)?.filter((job) => job.crewId === (crew?.id ?? null)) ?? [])}
						<td class="space-y-1.5 border-l border-border p-1.5 {crew ? '' : 'bg-brand-soft/20'}">
							{#each cellJobs as job (job.id)}
								<ScheduleJob {job} conflict={conflicts.has(job.id)} compact />
							{/each}
						</td>
					{/each}
				</tr>
			{/each}
		</tbody>
	</table>
</div>
