<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Check, ChevronDown, Search, X } from '@lucide/vue'
import { cn } from '@/lib/utils'
import { Input } from './ui/input'
import { Popover, PopoverContent, PopoverTrigger } from './ui/popover'

export interface SelectOption {
  value: string
  label: string
  disabled?: boolean
}

const props = withDefaults(
  defineProps<{
    modelValue: string
    options: SelectOption[]
    label: string
    placeholder?: string
    searchable?: boolean
    showSearchIcon?: boolean
    allowCustom?: boolean
    clearable?: boolean
    disabled?: boolean
    emptyText?: string
  }>(),
  {
    placeholder: '选择选项',
    searchable: false,
    showSearchIcon: true,
    allowCustom: false,
    clearable: false,
    disabled: false,
    emptyText: '没有匹配项',
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: string]
}>()

const open = ref(false)
const query = ref('')

watch(open, (isOpen) => {
  if (!isOpen) query.value = ''
})

const selectedOption = computed(() =>
  props.options.find((option) => option.value === props.modelValue),
)

const displayText = computed(() => selectedOption.value?.label ?? (props.modelValue || ''))

const filteredOptions = computed(() => {
  if (!props.searchable) return props.options
  const keyword = query.value.trim().toLowerCase()
  if (!keyword) return props.options
  return props.options.filter(
    (option) =>
      option.label.toLowerCase().includes(keyword) || option.value.toLowerCase().includes(keyword),
  )
})

const canAddCustom = computed(
  () =>
    props.allowCustom &&
    Boolean(query.value.trim()) &&
    !props.options.some((option) => option.value === query.value.trim()),
)

function selectOption(option: SelectOption) {
  if (option.disabled) return
  emit('update:modelValue', option.value)
  open.value = false
}

function selectCustom() {
  const value = query.value.trim()
  if (!value) return
  emit('update:modelValue', value)
  open.value = false
}

function clearValue(event: Event) {
  event.stopPropagation()
  emit('update:modelValue', '')
}
</script>

<template>
  <Popover v-model:open="open">
    <PopoverTrigger as-child>
      <button
        type="button"
        :disabled="disabled"
        :aria-label="label"
        class="flex h-9 w-full items-center justify-between gap-2 rounded-md border border-input bg-background px-3 py-1.5 text-sm text-foreground shadow-xs transition-colors cursor-pointer outline-none focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/40 disabled:cursor-not-allowed disabled:opacity-50"
      >
        <span :class="cn('truncate text-left', !displayText && 'text-muted-foreground')">
          {{ displayText || placeholder }}
        </span>
        <span class="flex shrink-0 items-center gap-1">
          <span
            v-if="clearable && modelValue && !disabled"
            role="button"
            tabindex="-1"
            class="rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground"
            @click="clearValue"
          >
            <X class="size-3.5" />
          </span>
          <ChevronDown
            class="size-4 text-muted-foreground transition-transform"
            :class="open && 'rotate-180'"
          />
        </span>
      </button>
    </PopoverTrigger>
    <PopoverContent align="start" class="w-(--reka-popover-trigger-width) min-w-52 p-1.5">
      <div v-if="searchable" class="relative mb-1.5">
        <Search
          v-if="showSearchIcon"
          class="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground"
        />
        <Input
          v-model="query"
          :placeholder="placeholder"
          :class="cn('h-8 text-xs', showSearchIcon && 'pl-8')"
          @keydown.enter.prevent="
            filteredOptions[0]
              ? selectOption(filteredOptions[0])
              : canAddCustom
                ? selectCustom()
                : undefined
          "
        />
      </div>
      <div class="max-h-60 overflow-y-auto space-y-0.5">
        <button
          v-for="option in filteredOptions"
          :key="option.value"
          type="button"
          :disabled="option.disabled"
          :class="
            cn(
              'flex w-full items-center justify-between gap-2 rounded-md px-2.5 py-1.5 text-left text-sm transition-colors cursor-pointer hover:bg-accent hover:text-accent-foreground disabled:pointer-events-none disabled:opacity-45',
              option.value === modelValue && 'bg-primary/15 text-foreground font-medium',
            )
          "
          @click="selectOption(option)"
        >
          <span class="truncate">{{ option.label }}</span>
          <Check v-if="option.value === modelValue" class="size-3.5 shrink-0 text-primary" />
        </button>
        <button
          v-if="canAddCustom"
          type="button"
          class="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-xs text-primary hover:bg-accent cursor-pointer"
          @click="selectCustom"
        >
          使用自定义值：{{ query.trim() }}
        </button>
        <div
          v-if="filteredOptions.length === 0 && !canAddCustom"
          class="px-2.5 py-3 text-center text-xs text-muted-foreground"
        >
          {{ emptyText }}
        </div>
      </div>
    </PopoverContent>
  </Popover>
</template>
