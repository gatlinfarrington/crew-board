<script lang="ts">
	import { QUESTIONS } from '#lib/data/landing.ts';
	import { ChevronDown } from '@lucide/svelte';

	let openIndex = $state<number | null>(null);

	function toggle(index: number) {
		openIndex = openIndex === index ? null : index;
	}
</script>

<section id="about" class="mx-auto grid max-w-6xl gap-6 px-5 pb-16 sm:px-8 sm:pb-24 lg:grid-cols-[1fr_1.8fr]">
	<h2 class="cb-heading lg:pt-5">Common questions</h2>
	<div class="divide-y divide-line border-y border-line">
		{#each QUESTIONS as item, i (item.question)}
			{const isOpen = $derived(openIndex === i)}
			{const panelId = $derived(`faq-panel-${i}`)}
			<div>
				<h3>
					<button
						type="button"
						aria-expanded={isOpen}
						aria-controls={panelId}
						onclick={() => toggle(i)}
						class="flex w-full cursor-pointer items-center justify-between gap-3 py-5 text-left text-lg font-semibold text-ink hover:text-brand"
					>
						<span>{item.question}</span>
						<ChevronDown
							class="size-5 shrink-0 text-brand transition-transform duration-300 ease-[var(--ease-glide)] {isOpen
								? 'rotate-180'
								: ''}"
							aria-hidden="true"
						/>
					</button>
				</h3>
				<div id={panelId} class="cb-accordion-panel" data-open={isOpen}>
					<div class="cb-accordion-inner">
						<div class="max-w-prose pb-6 leading-relaxed text-muted">
							{item.answer}
							{#if item.href}
								<a class="mt-3 block font-semibold text-brand underline underline-offset-4" href={item.href}>{item.link}</a>
							{/if}
						</div>
					</div>
				</div>
			</div>
		{/each}
	</div>
</section>
