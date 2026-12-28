<script lang="ts">
	import { Ban, CalendarClock, Check, Clock, TriangleAlert } from '@lucide/svelte';
	import { STATUS_META } from '#lib/utils/format.ts';
	import type { JobStatus } from '#lib/types/fsm.ts';

	let { status, compact = false }: { status: JobStatus; compact?: boolean } = $props();
	const icons = {
		scheduled: CalendarClock,
		in_progress: Clock,
		done: Check,
		needs_attention: TriangleAlert,
		cancelled: Ban
	};
	let Icon = $derived(icons[status]);
</script>

<span class="inline-flex items-center gap-1.5 font-semibold {STATUS_META[status].text} {compact ? 'text-[13px]' : 'text-sm'}">
	<Icon size={compact ? 15 : 17} class="shrink-0" aria-hidden="true" />{STATUS_META[status].label}
</span>
