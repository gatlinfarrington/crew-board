<script lang="ts">
	import { goto } from '$app/navigation';
	import { onMount } from 'svelte';

	onMount(() => {
		goto('/demo/board', { replaceState: true });
	});
</script>

<div class="py-12 text-center text-muted">Loading schedule…</div>
