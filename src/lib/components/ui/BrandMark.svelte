<script lang="ts">
	import { BRAND } from '#lib/config/brand.ts';
	import mark from '#lib/assets/favicon.svg';

	let {
		href = '/',
		compact = false,
		title = `${BRAND.name} home`
	}: {
		href?: string;
		compact?: boolean;
		title?: string;
	} = $props();
</script>

<a
	{href}
	{title}
	aria-label={title}
	class="flex shrink-0 items-center gap-2 rounded-full"
>
	<img src={mark} alt="" width="34" height="34" class="size-7 sm:size-8" />
	<span class="text-xl leading-none font-[800] tracking-[-0.06em] sm:text-[22px] {compact ? 'hidden min-[430px]:inline' : ''}">{BRAND.name}</span>
</a>
