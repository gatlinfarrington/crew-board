<script lang="ts">
	import { ArrowRight, CalendarDays, Check, Clock, MapPin, Smartphone, Users } from '@lucide/svelte';
	import { PREVIEW_JOBS, PREVIEW_VIEWS } from '#lib/data/landing.ts';
	import StatusPill from '#lib/components/StatusPill.svelte';
	import FakeDataBadge from '#lib/components/FakeDataBadge.svelte';
	import { glideTrack } from '#lib/utils/motion.ts';

	const icons = [CalendarDays, Users, Smartphone];
	let selected = $state(0);
	let view = $derived(PREVIEW_VIEWS[selected]!);
	let stops = $derived(selected === 0 ? PREVIEW_JOBS : PREVIEW_JOBS.filter(job => job.initials === 'AJ'));
</script>

<section id="before-after" aria-label="How it works" class="bg-field px-3 pb-16 sm:px-6 sm:pb-22">
	<div class="preview relative mx-auto max-w-[960px] rounded-3xl border border-line/80 bg-surface px-4 pt-4 sm:px-8 sm:pt-6">
		<div class="flex flex-col-reverse flex-wrap items-center justify-between gap-4 pb-5 md:flex-row">
			<h2 class="flex items-center gap-3 text-[22px] leading-tight font-bold tracking-[-0.04em] sm:text-2xl">
				<CalendarDays class="size-6 text-brand" /> {view.title}
			</h2>
			<div
				role="group"
				aria-label="Choose a view"
				{@attach glideTrack}
				class="cb-segmented cb-glide-track cb-glide-track-pill w-full rounded-full sm:w-auto"
			>
				{#each PREVIEW_VIEWS as option, index (option.label)}
					{const Icon = $derived(icons[index]!)}
					<button type="button" aria-pressed={selected === index} onclick={() => selected = index}
						class="cb-segmented-item flex flex-1 items-center justify-center gap-2 rounded-full px-2 text-sm sm:px-4 {selected === index ? 'cb-segmented-item-active' : ''}">
						<Icon class="hidden size-4 sm:block" />{option.label}
					</button>
				{/each}
			</div>
		</div>

		{#key selected}
			<div class="content border-y border-border sm:min-h-[264px]">
				{#if selected === 2}
					<div class="flex min-h-65 flex-col items-center justify-center gap-3 py-5 text-center">
						<StatusPill status={PREVIEW_JOBS[1].status} />
						<h3 class="text-xl font-bold">{PREVIEW_JOBS[1].title}</h3>
						<p class="inline-flex items-center gap-2 text-muted"><MapPin size={17} />{PREVIEW_JOBS[1].address}</p>
						<p class="inline-flex items-center gap-2 text-muted"><Clock size={17} />Started at {PREVIEW_JOBS[1].time}</p>
						<p class="font-medium">Sam and Luis are working on your kitchen sink.</p>
					</div>
				{:else}
					{#each stops as job (job.time)}
						<div class="grid min-h-[87px] grid-cols-[1fr_auto] items-center gap-x-4 gap-y-2 border-b border-border-subtle py-4 last:border-none sm:grid-cols-[6rem_1fr_auto] md:grid-cols-[7rem_1fr_10rem_8rem]">
							<span class="font-semibold tabular-nums">{job.time}</span>
							<div class="col-span-2 row-start-2 sm:col-span-1 sm:row-auto">
								<h3 class="text-[17px] font-bold">{job.title}</h3>
								<p class="mt-0.5 text-[15px] text-muted">{job.address}</p>
							</div>
							<div class="hidden items-center gap-2.5 text-[15px] font-medium md:flex">
								<span class="grid size-9 place-items-center rounded-full text-[13px] font-bold {job.initials === 'AJ' ? 'bg-brand-soft text-brand' : 'bg-teal-50 text-teal-800'}">{job.initials}</span>
								{job.crew}
							</div>
							<div class="justify-self-end">
								<StatusPill status={job.status} />
							</div>
						</div>
						{#if selected === 1 && job === PREVIEW_JOBS[2]}
							<p class="flex items-center gap-2 pb-5 text-[15px] text-muted"><Check size={17} class="text-brand" /> Use the side entrance. Ask for Maria at the counter.</p>
						{/if}
					{/each}
				{/if}
			</div>
		{/key}
		<div class="flex flex-wrap items-center justify-between gap-4 py-5">
			<p aria-live="polite" class="max-w-lg text-[15px] text-muted">{view.detail}</p>
			<a class="cb-btn cb-btn-subtle cb-btn-pill" href={view.href}>{view.link} <ArrowRight size={16} /></a>
		</div>
	</div>
	<div class="mx-auto mt-3 max-w-[960px]"><FakeDataBadge /></div>
</section>

<style>
	.preview { box-shadow: 0 4px 6px -4px rgb(62 33 23 / 6%), 0 22px 50px -20px rgb(62 33 23 / 15%); }
	.content { animation: show 180ms ease-out; }
	@keyframes show { from { opacity: 0; transform: translateY(4px); } }
</style>
