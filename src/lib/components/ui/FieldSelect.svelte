<script lang="ts" generics="T extends string | number | null">
	import { Select } from 'bits-ui';
	import { Check, ChevronDown } from '@lucide/svelte';

	let {
		label, value = $bindable(), options, placeholder = 'Choose an option',
		hideLabel = false, required = false, disabled = false, initialFocus = false,
		class: classes = '', onChange
	}: {
		label: string;
		value?: T;
		options: readonly { value: T; label: string; detail?: string; short?: string }[];
		placeholder?: string;
		hideLabel?: boolean;
		required?: boolean;
		disabled?: boolean;
		initialFocus?: boolean;
		class?: string;
		onChange?: (next: T) => void;
	} = $props();

	const id = $props.id();
	let trigger = $state<HTMLButtonElement | null>(null);
	let open = $state(false);
	// Keep numeric hours and null crew assignments typed across the string-only listbox.
	const key = (item: T) => `${typeof item}:${item}`;
	let selected = $derived(options.find(option => option.value === value));
	let items = $derived(options.map(option => ({ value: key(option.value), label: option.label })));

	function choose(next: string) {
		const choice = options.find(option => key(option.value) === next);
		if (!choice) return;
		value = choice.value;
		onChange?.(choice.value);
	}
</script>

<div class="min-w-0 {classes}">
	<label for={id} class={hideLabel ? 'sr-only' : 'cb-label mb-1.5'}>{label}</label>
	<Select.Root type="single" {items} value={selected ? key(selected.value) : ''}
		onValueChange={choose} bind:open {disabled} {required}>
		<Select.Trigger {id} bind:ref={trigger} aria-label={label} aria-describedby="{id}-value"
			data-initial-focus={initialFocus ? '' : undefined}
			class="cb-select flex min-w-0 items-center justify-between gap-2 px-3 text-left leading-snug hover:border-brand-border aria-expanded:border-brand aria-expanded:ring-2 aria-expanded:ring-brand/15 disabled:cursor-not-allowed disabled:bg-bg disabled:text-muted">
			<span id="{id}-value" class="min-w-0 wrap-anywhere {selected ? '' : 'text-muted'}">
				{selected?.short ?? selected?.label ?? placeholder}
			</span>
			<ChevronDown size={17} class="shrink-0 text-brand transition-transform {open ? 'rotate-180' : ''}" />
		</Select.Trigger>
		<Select.Portal to={trigger?.closest('dialog') ?? 'body'}>
			<Select.Content sideOffset={5} collisionPadding={10} align="start" preventScroll={false}
				class="cb-options z-50 rounded-2xl border border-line bg-surface p-1.5 text-ink shadow-xl outline-none">
				<Select.ScrollUpButton class="flex h-5 items-center justify-center text-brand">
					<ChevronDown size={16} class="rotate-180" />
				</Select.ScrollUpButton>
				<Select.Viewport class="overscroll-contain">
					{#each options as option (key(option.value))}
						<Select.Item value={key(option.value)} label={option.label}
							class="flex min-h-11 cursor-pointer items-center justify-between gap-2 rounded-[10px] px-3 py-2 text-[15px] leading-snug outline-none select-none data-highlighted:bg-bg data-selected:font-semibold data-selected:text-brand data-highlighted:data-selected:bg-brand-soft">
							{#snippet children({ selected: chosen })}
								<span class="min-w-0 wrap-anywhere">
									{option.label}
									{#if option.detail}
										<span class="mt-0.5 block text-sm font-normal text-muted">{option.detail}</span>
									{/if}
								</span>
								{#if chosen}<Check size={17} class="shrink-0 text-brand" />{/if}
							{/snippet}
						</Select.Item>
					{/each}
				</Select.Viewport>
				<Select.ScrollDownButton class="flex h-5 items-center justify-center text-brand">
					<ChevronDown size={16} />
				</Select.ScrollDownButton>
			</Select.Content>
		</Select.Portal>
	</Select.Root>
</div>

<style>
	:global(.cb-options) {
		width: min(max(12rem, var(--bits-select-anchor-width)), 100vw - 20px);
		transform-origin: var(--bits-select-content-transform-origin);
		animation: reveal 145ms ease-out;
	}
	:global(.cb-options [data-select-viewport]) {
		/* Leave room for both scroll hints when the list is halfway down. */
		max-height: min(19rem, 48dvh, var(--bits-select-content-available-height) - 56px);
	}
	@keyframes reveal {
		from { transform: scale(.975); opacity: 0; }
	}
</style>
