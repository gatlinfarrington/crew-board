<script lang="ts">
	import { demo } from '#lib/stores/demo.svelte.ts';
	import { CircleAlert, CheckCircle2 } from '@lucide/svelte';
	import { fly } from 'svelte/transition';
	import { prefersReducedMotion } from 'svelte/motion';
</script>

<div role="status" aria-live="polite">
	{#if demo.bannerMessage}
		<div
			in:fly={{ y: -6, duration: prefersReducedMotion.current ? 0 : 160 }}
			class="flex items-center justify-between gap-3 rounded-xl border border-border bg-surface px-3 text-[15px] font-medium shadow-sm"
		>
			<div class="flex items-center gap-2.5 py-1.5 wrap-anywhere">
				{#if demo.bannerTone === 'warning'}
					<CircleAlert class="size-5 shrink-0 text-amber-800" />
				{:else}
					<CheckCircle2 class="size-5 shrink-0 text-emerald-700" />
				{/if}
				<span>{demo.bannerMessage}</span>
			</div>
			<button
				type="button"
				onclick={() => (demo.bannerMessage = null)}
				class="min-h-9 rounded-md px-2 text-sm font-semibold text-brand hover:bg-brand-soft"
			>
				Dismiss
			</button>
		</div>
	{/if}
</div>

<style>
	:global(html:has(dialog[open])) [role='status'] {
		display: none;
	}
</style>
