<script lang="ts">
	import { beforeNavigate, goto } from '$app/navigation';
	import ConfirmDialog from './ConfirmDialog.svelte';
	import { X } from '@lucide/svelte';
	import { tick, type Snippet } from 'svelte';

	let {
		open,
		title,
		subtitle = '',
		maxWidthClass = 'max-w-xl',
		drawer = false,
		dirty = false,
		onclose,
		children,
		footer
	}: {
		open: boolean;
		title: string;
		subtitle?: string;
		maxWidthClass?: string;
		drawer?: boolean;
		dirty?: boolean;
		onclose: () => void;
		children: Snippet;
		footer?: Snippet<[() => void]>;
	} = $props();

	let dialog: HTMLDialogElement;
	let confirmation: ConfirmDialog;
	let resume: (() => void) | undefined;
	let startedOutside = false;

	$effect(() => {
		if (!open) {
			confirmation.close();
			dialog.close();
			return;
		}
		if (dialog.open) return;
		dialog.showModal();
		if (window.matchMedia('(pointer: fine)').matches) {
			dialog.querySelector<HTMLElement>('[data-initial-focus]')?.focus();
		}
	});

	function requestClose() {
		resume = undefined;
		if (dirty) confirmation.show();
		else onclose();
	}

	async function discard() {
		const navigate = resume;
		onclose();
		await tick();
		navigate?.();
	}

	beforeNavigate((navigation) => {
		if (!open) return;
		if (navigation.type === 'leave') {
			if (dirty) navigation.cancel();
			return;
		}
		if (!dirty) {
			onclose();
			return;
		}
		navigation.cancel();
		const url = navigation.to?.url;
		resume = navigation.type === 'popstate'
			? () => history.go(navigation.delta)
			: () => {
				if (!url) return;
				if (navigation.willUnload) window.location.assign(url);
				else void goto(url);
			};
		confirmation.show();
	});
</script>

<dialog
	bind:this={dialog}
	aria-label={title}
	class="cb-panel w-full overflow-visible bg-surface p-0 text-ink shadow-2xl print:hidden {maxWidthClass} {drawer ? 'drawer' : ''}"
	oncancel={(event) => {
		event.preventDefault();
		requestClose();
	}}
	onpointerdown={(event) => (startedOutside = event.target === dialog)}
	onclick={(event) => {
		if (startedOutside && event.target === dialog) requestClose();
	}}
>
	{#if open}
		<div class="flex h-[inherit] max-h-[inherit] flex-col overflow-hidden rounded-[inherit]">
			<header class="flex items-center justify-between gap-3 border-b border-border px-4 py-3 sm:px-6 sm:py-4">
				<div class="min-w-0 wrap-anywhere">
					<h2 tabindex="-1" class="text-xl font-bold text-ink outline-none">{title}</h2>
					{#if subtitle}
						<p class="mt-0.5 text-sm text-muted">{subtitle}</p>
					{/if}
				</div>
				<button type="button" onclick={requestClose} class="cb-btn cb-btn-secondary cb-btn-sm shrink-0">
					<X class="h-4 w-4" />
					<span>Close</span>
				</button>
			</header>
			<div class="min-h-0 grow overflow-y-auto overscroll-contain scroll-py-4">
				{@render children()}
			</div>
			{#if footer}
				<footer class="flex shrink-0 flex-wrap items-center justify-end gap-2 border-t border-border px-4 py-3 sm:px-6 sm:py-4">
					{@render footer(requestClose)}
				</footer>
			{/if}
		</div>
	{/if}
</dialog>

<ConfirmDialog bind:this={confirmation} title="Discard unsaved changes?"
	description="If you close now, your changes will be lost."
	cancel="Keep editing" confirm="Discard changes" onconfirm={discard} />

<style>
	:global(html:has(dialog.cb-panel[open])) {
		overflow: hidden;
	}

	dialog::backdrop {
		background: color-mix(in srgb, var(--color-ink) 36%, transparent);
	}

	.cb-panel {
		margin: auto;
		max-height: 92dvh;
		border-radius: 1rem;
	}

	.drawer {
		margin-right: 0;
		height: 100dvh;
		max-height: 100dvh;
		border-radius: 0;
	}

	footer {
		padding-bottom: max(0.75rem, env(safe-area-inset-bottom));
	}

	@media (width < 40rem), (height < 32rem) {
		.cb-panel {
			max-height: 100dvh;
			border-radius: 0;
		}
		.cb-panel:has(footer) {
			height: 100dvh;
		}
	}

	@media (prefers-reduced-motion: no-preference) {
		.cb-panel[open] {
			animation: enter 150ms ease-out;
		}
		.drawer {
			--from: translateX(1.5rem);
		}
	}

	@keyframes enter {
		from {
			opacity: 0;
			transform: var(--from, scale(0.98));
		}
	}
</style>
