<script lang="ts">
	import { GLIDE_EASING, prefersReducedMotion } from '#lib/utils/motion.ts';

	let {
		value,
		class: className = ''
	}: {
		value: string;
		class?: string;
	} = $props();

	let root: HTMLSpanElement | undefined = $state();
	let prevValue = '';

	let chars = $derived([...value]);

	$effect(() => {
		const next = value;
		const previous = prevValue;
		prevValue = next;

		if (!root || !previous || previous === next || prefersReducedMotion()) return;

		const spans = root.querySelectorAll<HTMLElement>('[data-roll-char]');
		const prevChars = [...previous];
		const nextChars = [...next];

		// Compare right-aligned so unchanged prefix/suffix characters stay calm while changed digits roll
		nextChars.forEach((ch, idx) => {
			const prevIdx = prevChars.length - (nextChars.length - idx);
			const prevCh = prevIdx >= 0 ? prevChars[prevIdx] : undefined;
			const el = spans[idx];
			if (!el || ch === prevCh) return;

			el.animate(
				[
					{ transform: 'translate3d(0, 7px, 0)', opacity: 0.2 },
					{ transform: 'translate3d(0, 0, 0)', opacity: 1 }
				],
				{
					duration: 270,
					easing: GLIDE_EASING
				}
			);
		});
	});
</script>

<span
	bind:this={root}
	class="inline-flex items-baseline tabular-nums {className}"
	aria-label={value}
>
	{#each chars as ch, i (i)}
		<span data-roll-char aria-hidden="true" class="inline-block will-change-transform">
			{ch === ' ' ? '\u00A0' : ch}
		</span>
	{/each}
</span>
