<script module lang="ts">
	export interface FilterOption<TValue extends string> {
		value: TValue;
		label: string;
		count?: number;
	}
</script>

<script lang="ts" generics="T extends string">
	let {
		options,
		value = $bindable(),
		compact = false
	}: {
		options: FilterOption<T>[];
		value: T;
		compact?: boolean;
	} = $props();
</script>

<div class="flex flex-wrap items-center gap-1.5">
	{#each options as opt (opt.value)}
		<button
			type="button"
			aria-pressed={value === opt.value}
			onclick={() => (value = opt.value)}
			class="cb-pill-tab {compact ? 'min-h-9 px-3 text-sm' : ''} {value === opt.value
				? 'cb-pill-tab-active font-bold ring-1 ring-brand-border ring-inset'
				: 'text-muted hover:bg-surface hover:text-ink'}"
		>
			{opt.label}{#if opt.count !== undefined}{' '}({opt.count}){/if}
		</button>
	{/each}
</div>
