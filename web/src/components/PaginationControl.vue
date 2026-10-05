<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { LuChevronLeft, LuChevronRight, LuChevronsLeft, LuChevronsRight } from 'vue-icons-plus/lu'

const props = withDefaults(
  defineProps<{
    page: number
    totalPages: number
    label?: string
  }>(),
  { label: '分页导航' },
)

const emit = defineEmits<{
  'update:page': [page: number]
}>()

const jumpPage = ref(props.page)

watch(
  () => props.page,
  (page) => {
    jumpPage.value = page
  },
)

const pageTokens = computed(() => {
  const pages = new Set([1, props.totalPages, props.page - 1, props.page, props.page + 1])
  const ordered = [...pages]
    .filter((page) => page >= 1 && page <= props.totalPages)
    .sort((left, right) => left - right)
  const tokens: Array<number | string> = []
  for (const page of ordered) {
    const previous = tokens.at(-1)
    if (typeof previous === 'number' && page - previous > 1) tokens.push(`ellipsis-${previous}`)
    tokens.push(page)
  }
  return tokens
})

function goTo(page: number) {
  const target = Math.min(
    Math.max(Number.isFinite(page) ? Math.trunc(page) : 1, 1),
    props.totalPages,
  )
  jumpPage.value = target
  emit('update:page', target)
}

function jump() {
  goTo(jumpPage.value)
}

/** 远离当前页的页码（以及省略号）在窄容器中隐藏，保证分页条始终单行。 */
function isFarToken(token: number | string): boolean {
  return typeof token === 'string' || Math.abs(token - props.page) > 1
}
</script>

<template>
  <nav class="pagination-control tone-accent" :aria-label="label">
    <div class="pagination-control__pages">
      <button type="button" :disabled="page === 1" aria-label="首页" @click="goTo(1)">
        <LuChevronsLeft aria-hidden="true" />
      </button>
      <button type="button" :disabled="page === 1" aria-label="前一页" @click="goTo(page - 1)">
        <LuChevronLeft aria-hidden="true" />
      </button>
      <template v-for="token in pageTokens" :key="token">
        <span
          v-if="typeof token === 'string'"
          class="pagination-control__ellipsis pagination-control__token--far"
          aria-hidden="true"
          >…</span
        >
        <button
          v-else
          type="button"
          class="pagination-control__page"
          :class="{ current: token === page, 'pagination-control__token--far': isFarToken(token) }"
          :aria-current="token === page ? 'page' : undefined"
          :aria-label="`第 ${token} 页`"
          @click="goTo(token)"
        >
          {{ token }}
        </button>
      </template>
      <button
        type="button"
        :disabled="page === totalPages"
        aria-label="下一页"
        @click="goTo(page + 1)"
      >
        <LuChevronRight aria-hidden="true" />
      </button>
      <button
        type="button"
        :disabled="page === totalPages"
        aria-label="末页"
        @click="goTo(totalPages)"
      >
        <LuChevronsRight aria-hidden="true" />
      </button>
    </div>

    <span class="pagination-control__status" aria-live="polite"
      >第 {{ page }} / {{ totalPages }} 页</span
    >

    <label class="pagination-control__jump">
      <span>跳至</span>
      <input
        v-model.number="jumpPage"
        type="number"
        min="1"
        :max="totalPages"
        aria-label="跳转页码"
        @keyup.enter="jump"
      />
      <span>页</span>
      <button type="button" @click="jump">确定</button>
    </label>
  </nav>
</template>

<style scoped>
.pagination-control {
  container-type: inline-size;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 10px;
  padding: 8px 0;
  color: var(--text-secondary);
}
.pagination-control__pages {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}
/* 容器过窄时隐藏远离当前页的页码与省略号：分页按钮始终单行，不换行也不裁切。
   选择器需带 __pages 以压过 `.pagination-control__pages button { display: grid }`。 */
@container (max-width: 340px) {
  .pagination-control__pages .pagination-control__token--far {
    display: none;
  }
}
.pagination-control button,
.pagination-control input {
  height: 28px;
  border: 1px solid var(--control-border);
  border-radius: 7px;
  background: var(--surface-strong);
  color: var(--text-secondary);
  font: inherit;
  font-size: 11px;
}
.pagination-control button {
  min-width: 28px;
  padding: 0 8px;
  cursor: pointer;
}
.pagination-control__pages button {
  display: grid;
  place-items: center;
  padding: 0;
}
.pagination-control__pages button svg {
  width: 14px;
  height: 14px;
}
.pagination-control button:hover:not(:disabled) {
  border-color: var(--tone);
  color: var(--tone);
}
.pagination-control button:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
.pagination-control__page.current {
  border-color: var(--tone);
  background: var(--tone-soft);
  color: var(--tone);
  font-weight: 800;
}
.pagination-control__ellipsis {
  min-width: 20px;
  color: var(--muted);
  text-align: center;
}
.pagination-control__status {
  color: var(--text-tertiary);
  font-size: 10px;
  line-height: 1;
  white-space: nowrap;
}
.pagination-control__jump {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-left: auto;
  color: var(--text-tertiary);
  font-size: 10px;
  line-height: 1;
  white-space: nowrap;
}
.pagination-control__jump input {
  width: 56px;
  padding: 0 7px;
  color: var(--ink);
}
.pagination-control__jump button {
  color: var(--tone);
  font-weight: 750;
}
@media (max-width: 600px) {
  .pagination-control__jump {
    margin-left: 0;
  }
}
</style>
