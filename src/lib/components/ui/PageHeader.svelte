<script lang="ts">
	import type { Snippet } from 'svelte';

	let {
		title,
		eyebrow = '',
		badge = '',
		description = '',
		descriptionSnippet,
		actions,
		toolbar
	}: {
		title: string;
		eyebrow?: string;
		badge?: string;
		description?: string;
		descriptionSnippet?: Snippet;
		actions?: Snippet;
		toolbar?: Snippet;
	} = $props();
</script>

<div class="pt-1 pb-1 sm:pt-3">
	<div class="flex flex-wrap items-center justify-between gap-4">
		<div class="min-w-0 wrap-anywhere">
			{#if eyebrow}
				<div class="cb-eyebrow mb-1">{eyebrow}</div>
			{/if}
			<div class="flex flex-wrap items-center gap-x-3 gap-y-1">
				<h1 class="text-[28px] leading-tight font-[750] tracking-[-0.045em] sm:text-[32px]">{title}</h1>
				{#if badge}
					<span class="text-[15px] font-medium text-muted">
						{badge}
					</span>
				{/if}
			</div>
			{#if descriptionSnippet}
				<p class="mt-1 text-[15px] text-muted">{@render descriptionSnippet()}</p>
			{:else if description}
				<p class="mt-1 max-w-prose text-[15px] text-muted">{description}</p>
			{/if}
		</div>

		{#if actions}
			<div class="flex min-w-0 flex-wrap items-center gap-2 max-sm:w-full">
				{@render actions()}
			</div>
		{/if}
	</div>

	{#if toolbar}
		<div class="mt-5">
			{@render toolbar()}
		</div>
	{/if}
</div>
