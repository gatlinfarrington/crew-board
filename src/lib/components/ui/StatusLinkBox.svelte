<script lang="ts">
	import { buildAbsoluteUrl, copyToClipboard } from '#lib/utils/browser.ts';
	import { Check, ClipboardCopy, ExternalLink } from '@lucide/svelte';

	let {
		href,
		title = 'Customer status link',
		description
	}: {
		href: string;
		title?: string;
		description: string;
	} = $props();

	let result = $state<'ready' | 'copied' | 'manual'>('ready');
	let copyBtn: HTMLButtonElement | undefined = $state();
	let lockedWidth = $state<number | null>(null);
	let resetTimer: ReturnType<typeof setTimeout> | undefined;

	async function handleCopy() {
		clearTimeout(resetTimer);
		const ok = await copyToClipboard(buildAbsoluteUrl(href));
		if (ok) {
			if (copyBtn && lockedWidth === null) {
				lockedWidth = copyBtn.offsetWidth;
			}
			result = 'copied';
			resetTimer = setTimeout(() => {
				result = 'ready';
				lockedWidth = null;
			}, 1800);
		} else {
			lockedWidth = null;
			result = 'manual';
		}
	}

	$effect(() => () => clearTimeout(resetTimer));
</script>

<div class="cb-card-brand p-4">
	<div class="font-bold text-ink">{title}</div>
	<p class="mt-1 text-[15px] text-muted">{description}</p>
	<div class="mt-3 flex flex-wrap items-center gap-2">
		<button
			bind:this={copyBtn}
			type="button"
			onclick={handleCopy}
			style={lockedWidth ? `min-width: ${lockedWidth}px` : undefined}
			class="cb-btn cb-btn-sm {result === 'copied'
				? 'border border-emerald-300 bg-emerald-50 text-emerald-800 hover:bg-emerald-50'
				: 'cb-btn-secondary'}"
		>
			{#if result === 'copied'}
				<Check class="cb-icon-pop size-4 text-emerald-700" aria-hidden="true" />
				<span class="cb-label-roll">Copied</span>
			{:else}
				<ClipboardCopy class="size-4 text-brand" aria-hidden="true" />
				<span>Copy link</span>
			{/if}
		</button>
		<a {href} class="cb-btn cb-btn-primary cb-btn-sm">
			<ExternalLink class="h-3.5 w-3.5" aria-hidden="true" />
			<span>View customer page</span>
		</a>
	</div>
	<div role="status" aria-live="polite">
		{#if result === 'manual'}
			<label class="mt-3 block text-sm">Couldn’t copy automatically. Select and copy this link:
				<input readonly class="cb-input mt-1" value={buildAbsoluteUrl(href)} onfocus={(e) => e.currentTarget.select()} />
			</label>
		{:else if result === 'copied'}
			<span class="sr-only">Customer status link copied to clipboard</span>
		{/if}
	</div>
</div>
