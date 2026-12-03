<script setup lang="ts">
import { computed, ref } from 'vue'
import { Check, ChevronDown, Search, X } from '@lucide/vue'
import { cn } from '@/lib/utils'
import { localizeLanguage } from '@/i18n'
import { LANGUAGE_OPTIONS } from './languages'
import { Badge } from './ui/badge'
import { Input } from './ui/input'
import { Popover, PopoverContent, PopoverTrigger } from './ui/popover'

const props = defineProps<{
  modelValue: string[]
  label: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string[]]
}>()

const open = ref(false)
const query = ref('')

const filteredOptions = computed(() => {
  const keyword = query.value.trim().toLowerCase()
  if (!keyword) return LANGUAGE_OPTIONS
  return LANGUAGE_OPTIONS.filter(
    (option) =>
      option.label.toLowerCase().includes(keyword) ||
      option.value.toLowerCase().includes(keyword) ||
      localizeLanguage(option.value).toLowerCase().includes(keyword),
  )
})

function toggle(value: string) {
  emit(
    'update:modelValue',
    props.modelValue.includes(value)
      ? props.modelValue.filter((selected) => selected !== value)
      : [...props.modelValue, value],
  )
}

function addCustom() {
  const value = query.value.trim()
  if (value && !props.modelValue.includes(value)) {
    emit('update:modelValue', [...props.modelValue, value])
  }
  query.value = ''
}

function remove(value: string) {
  emit(
    'update:modelValue',
    props.modelValue.filter((selected) => selected !== value),
  )
}
</script>

<template>
  <Popover v-model:open="open">
    <PopoverTrigger as-child>
      <button
        type="button"
        :aria-label="label"
        class="flex min-h-9 w-full items-center justify-between gap-2 rounded-md border border-input bg-background px-2.5 py-1.5 text-sm text-foreground shadow-xs transition-colors cursor-pointer outline-none focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/40"
      >
        <div v-if="modelValue.length > 0" class="flex flex-wrap items-center gap-1">
          <Badge v-for="code in modelValue" :key="code" variant="secondary" class="gap-1 pr-1">
            <span>{{ localizeLanguage(code) }}</span>
            <span
              role="button"
              tabindex="-1"
              class="rounded-sm p-0.5 hover:bg-background/60 cursor-pointer"
              @click.stop="remove(code)"
            >
              <X class="size-2.5" />
            </span>
          </Badge>
        </div>
        <span v-else class="text-xs text-muted-foreground">选择语言…</span>
        <ChevronDown
          class="size-4 shrink-0 text-muted-foreground transition-transform"
          :class="open && 'rotate-180'"
        />
      </button>
    </PopoverTrigger>
    <PopoverContent align="start" class="w-(--reka-popover-trigger-width) min-w-56 p-1.5">
      <div class="relative mb-1.5">
        <Search
          class="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground"
        />
        <Input
          v-model="query"
          placeholder="搜索语言或输入 BCP 47 代码…"
          class="h-8 pl-8 text-xs"
          @keydown.enter.prevent="
            filteredOptions[0] ? toggle(filteredOptions[0].value) : addCustom()
          "
        />
      </div>
      <div class="max-h-56 overflow-y-auto space-y-0.5">
        <button
          v-for="option in filteredOptions"
          :key="option.value"
          type="button"
          :class="
            cn(
              'flex w-full items-center justify-between gap-2 rounded-md px-2.5 py-1.5 text-left text-xs transition-colors cursor-pointer hover:bg-accent',
              modelValue.includes(option.value) && 'bg-primary/15 font-medium',
            )
          "
          @click="toggle(option.value)"
        >
          <span>
            {{ localizeLanguage(option.value) }}
            <span class="ml-1 font-mono text-[11px] text-muted-foreground">{{ option.value }}</span>
          </span>
          <Check v-if="modelValue.includes(option.value)" class="size-3.5 text-primary" />
        </button>
        <button
          v-if="query.trim() && !filteredOptions.some((o) => o.value === query.trim())"
          type="button"
          class="flex w-full items-center rounded-md px-2.5 py-1.5 text-left text-xs text-primary hover:bg-accent cursor-pointer"
          @click="addCustom"
        >
          添加自定义语言：{{ query.trim() }}
        </button>
      </div>
    </PopoverContent>
  </Popover>
</template>
