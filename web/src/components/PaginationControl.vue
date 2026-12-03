<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ChevronLeft, ChevronRight, ChevronsLeft, ChevronsRight } from '@lucide/vue'
import { Button } from './ui/button'
import { Input } from './ui/input'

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

const jumpText = ref(String(props.page))

watch(
  () => props.page,
  (page) => {
    jumpText.value = String(page)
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
  jumpText.value = String(target)
  emit('update:page', target)
}

function jump() {
  const parsed = Number.parseInt(jumpText.value, 10)
  if (Number.isFinite(parsed)) goTo(parsed)
  else jumpText.value = String(props.page)
}
</script>

<template>
  <nav class="flex flex-wrap items-center justify-between gap-2 pt-2" :aria-label="label">
    <div class="flex items-center gap-1">
      <Button
        variant="outline"
        size="icon-xs"
        :disabled="page <= 1"
        aria-label="首页"
        @click="goTo(1)"
      >
        <ChevronsLeft class="size-3.5" />
      </Button>
      <Button
        variant="outline"
        size="icon-xs"
        :disabled="page <= 1"
        aria-label="前一页"
        @click="goTo(page - 1)"
      >
        <ChevronLeft class="size-3.5" />
      </Button>
      <template v-for="token in pageTokens" :key="token">
        <span v-if="typeof token === 'string'" class="px-1 text-xs text-muted-foreground">…</span>
        <Button
          v-else
          :variant="token === page ? 'default' : 'ghost'"
          size="xs"
          class="min-w-7 px-2 tabular-nums"
          :aria-current="token === page ? 'page' : undefined"
          @click="goTo(token)"
        >
          {{ token }}
        </Button>
      </template>
      <Button
        variant="outline"
        size="icon-xs"
        :disabled="page >= totalPages"
        aria-label="下一页"
        @click="goTo(page + 1)"
      >
        <ChevronRight class="size-3.5" />
      </Button>
      <Button
        variant="outline"
        size="icon-xs"
        :disabled="page >= totalPages"
        aria-label="末页"
        @click="goTo(totalPages)"
      >
        <ChevronsRight class="size-3.5" />
      </Button>
    </div>
    <form class="flex items-center gap-1.5 text-xs text-muted-foreground" @submit.prevent="jump">
      <Input
        v-model="jumpText"
        inputmode="numeric"
        class="h-7 w-14 px-2 text-center text-xs tabular-nums"
      />
      <span class="tabular-nums">/ {{ totalPages }}</span>
    </form>
  </nav>
</template>
