<script lang="ts">
	// Reusable pagination bar. `page` and `totalPages` are 1-indexed.
	// `go(page)` is called when the user navigates.
	let { page, totalPages, total, go }: {
		page: number;
		totalPages: number;
		total?: number;
		go: (p: number) => void;
	} = $props();

	let jump = $state('');

	function jumpTo() {
		const p = parseInt(jump);
		if (!isNaN(p)) go(Math.min(Math.max(p, 1), totalPages));
		jump = '';
	}
</script>

{#if totalPages > 1}
	<div class="pagination">
		<button class="page-btn" onclick={() => go(1)} disabled={page <= 1} aria-label="First page">
			<span class="material-symbols-outlined">first_page</span>
		</button>
		<button class="page-btn" onclick={() => go(page - 1)} disabled={page <= 1} aria-label="Previous page">
			<span class="material-symbols-outlined">chevron_left</span>
		</button>

		<span class="page-info">
			Page
			<input
				type="number"
				class="page-jump"
				bind:value={jump}
				placeholder="{page}"
				min="1"
				max={totalPages}
				onkeydown={(e) => e.key === 'Enter' && jumpTo()}
			/>
			of {totalPages}
			{#if total !== undefined}
				<span class="page-total">({total.toLocaleString()} total)</span>
			{/if}
		</span>

		<button class="page-btn" onclick={() => go(page + 1)} disabled={page >= totalPages} aria-label="Next page">
			<span class="material-symbols-outlined">chevron_right</span>
		</button>
		<button class="page-btn" onclick={() => go(totalPages)} disabled={page >= totalPages} aria-label="Last page">
			<span class="material-symbols-outlined">last_page</span>
		</button>
	</div>
{/if}

<style>
	.pagination { display:flex; justify-content:center; align-items:center; gap:8px; padding:16px 0; }
	.page-btn {
		display:flex; align-items:center; justify-content:center;
		width:34px; height:34px; border-radius:8px;
		background:transparent; border:1px solid #2a2a2a; color:#d4d4d4;
		cursor:pointer; transition:background .12s, border-color .12s;
	}
	.page-btn:hover:not(:disabled) { background:#1c1c1c; border-color:#555; }
	.page-btn:disabled { opacity:0.3; cursor:default; }
	.page-btn .material-symbols-outlined { font-size:18px; }
	.page-info { display:flex; align-items:center; gap:6px; color:#9a9a9a; font-size:13px; }
	.page-jump {
		width:52px; padding:4px 8px; text-align:center;
		background:#101010; border:1px solid #2a2a2a; border-radius:6px;
		color:#f5f5f5; font-size:13px;
	}
	.page-jump:focus { border-color:#888; outline:none; }
	.page-jump::-webkit-outer-spin-button,
	.page-jump::-webkit-inner-spin-button { -webkit-appearance:none; margin:0; }
	.page-jump[type=number] { -moz-appearance:textfield; }
	.page-total { color:#6a6a6a; }
</style>
