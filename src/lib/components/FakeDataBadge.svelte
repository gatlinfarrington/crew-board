<script lang="ts">
	let { label = 'Fake data' }: { label?: string } = $props();
</script>

<div
	class="pointer-events-none flex justify-end print:hidden"
	aria-label="Mock data indicator"
>
	<div
		class="inline-flex items-center gap-1.5 px-2 py-1 text-xs font-medium text-muted"
	>
		<span class="h-1.5 w-1.5 rounded-full bg-brand"></span>
		<span>{label}</span>
	</div>
</div>
