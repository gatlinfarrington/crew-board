<script module lang="ts">
	export type BadgeTone = 'brand' | 'neutral' | 'blue' | 'amber' | 'green' | 'red';
</script>

<script lang="ts">
	import type { Snippet } from 'svelte';

	let {
		tone = 'neutral',
		dot = false,
		compact = false,
		children
	}: {
		tone?: BadgeTone;
		dot?: boolean;
		compact?: boolean;
		children: Snippet;
	} = $props();

	const TONE_CLASSES: Record<BadgeTone, { pill: string; dot: string }> = {
		brand: {
			pill: 'border-brand-border bg-brand-soft text-brand',
			dot: 'bg-brand'
		},
		neutral: {
			pill: 'border-border bg-bg text-muted',
			dot: 'bg-muted'
		},
		blue: {
			pill: 'border-blue-200 bg-blue-50 text-blue-700',
			dot: 'bg-blue-600'
		},
		amber: {
			pill: 'border-amber-200 bg-amber-50 text-amber-800',
			dot: 'bg-amber-500'
		},
		green: {
			pill: 'border-emerald-200 bg-emerald-50 text-emerald-800',
			dot: 'bg-emerald-600'
		},
		red: {
			pill: 'border-red-200 bg-red-50 text-danger',
			dot: 'bg-danger'
		}
	};

	let style = $derived(TONE_CLASSES[tone]);
</script>

<span
	class="inline-flex items-center gap-1.5 rounded-full border font-semibold whitespace-nowrap {style.pill} {compact
		? 'px-2 py-0.5 text-xs'
		: 'px-2.5 py-1 text-xs'}"
>
	{#if dot}
		<span class="h-1.5 w-1.5 rounded-full {style.dot}"></span>
	{/if}
	{@render children()}
</span>
