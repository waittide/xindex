<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Calendar as CalendarIcon, ChevronLeft, ChevronRight, X } from '@lucide/vue'
import { cn } from '@/lib/utils'
import { Button } from '../button'
import { Input } from '../input'
import { Popover, PopoverContent, PopoverTrigger } from '../popover'

const props = withDefaults(
  defineProps<{
    modelValue?: string
    placeholder?: string
    disabled?: boolean
  }>(),
  {
    modelValue: '',
    placeholder: 'YYYY-MM-DD',
    disabled: false,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: string]
}>()

const open = ref(false)
const now = new Date()
const viewYear = ref(now.getFullYear())
const viewMonth = ref(now.getMonth() + 1) // 1..12

function parseIso(raw: string): { y: number; m: number; d: number } | null {
  const m = /^(d{4})-(d{2})-(d{2})$/.exec(raw.trim())
  if (!m) return null
  const y = Number(m[1])
  const mo = Number(m[2])
  const d = Number(m[3])
  if (mo < 1 || mo > 12 || d < 1 || d > 31) return null
  return { y, m: mo, d }
}

watch(
  () => props.modelValue,
  (val) => {
    const parsed = parseIso(val ?? '')
    if (parsed) {
      viewYear.value = parsed.y
      viewMonth.value = parsed.m
    }
  },
  { immediate: true },
)

const weekHeaders = ['一', '二', '三', '四', '五', '六', '日']

const cells = computed(() => {
  const firstDay = new Date(Date.UTC(viewYear.value, viewMonth.value - 1, 1))
  const startOffset = (firstDay.getUTCDay() + 6) % 7
  const totalDays = new Date(Date.UTC(viewYear.value, viewMonth.value, 0)).getUTCDate()
  const items: Array<{ day: number | null; iso: string }> = []
  for (let i = 0; i < startOffset; i++) items.push({ day: null, iso: `pad-${i}` })
  for (let d = 1; d <= totalDays; d++) {
    const iso = `${String(viewYear.value).padStart(4, '0')}-${String(viewMonth.value).padStart(2, '0')}-${String(d).padStart(2, '0')}`
    items.push({ day: d, iso })
  }
  return items
})

function prevMonth() {
  if (viewMonth.value === 1) {
    viewYear.value -= 1
    viewMonth.value = 12
  } else {
    viewMonth.value -= 1
  }
}

function nextMonth() {
  if (viewMonth.value === 12) {
    viewYear.value += 1
    viewMonth.value = 1
  } else {
    viewMonth.value += 1
  }
}

function selectDay(iso: string) {
  emit('update:modelValue', iso)
  open.value = false
}

function selectToday() {
  const d = new Date()
  const iso = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
  emit('update:modelValue', iso)
  open.value = false
}

function clear() {
  emit('update:modelValue', '')
}
</script>

<template>
  <div class="flex items-center gap-1.5">
    <div class="relative flex-1">
      <Input
        :model-value="modelValue"
        :placeholder="placeholder"
        :disabled="disabled"
        class="pr-8 font-mono text-xs"
        @update:model-value="(v) => emit('update:modelValue', v)"
      />
      <button
        v-if="modelValue && !disabled"
        type="button"
        class="absolute right-2 top-1/2 -translate-y-1/2 rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer"
        @click="clear"
      >
        <X class="size-3.5" />
      </button>
    </div>
    <Popover v-model:open="open">
      <PopoverTrigger as-child>
        <Button variant="outline" size="icon" :disabled="disabled" aria-label="选择日期">
          <CalendarIcon class="size-4" />
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" class="w-64 p-3">
        <div class="mb-2 flex items-center justify-between gap-1">
          <Button variant="ghost" size="icon-xs" @click="prevMonth">
            <ChevronLeft class="size-4" />
          </Button>
          <div class="flex items-center gap-1 text-sm font-medium">
            <button
              type="button"
              class="rounded px-1.5 py-0.5 hover:bg-accent cursor-pointer"
              @click="viewYear -= 1"
            >
              -
            </button>
            <span class="min-w-20 text-center tabular-nums">
              {{ viewYear }}-{{ String(viewMonth).padStart(2, '0') }}
            </span>
            <button
              type="button"
              class="rounded px-1.5 py-0.5 hover:bg-accent cursor-pointer"
              @click="viewYear += 1"
            >
              +
            </button>
          </div>
          <Button variant="ghost" size="icon-xs" @click="nextMonth">
            <ChevronRight class="size-4" />
          </Button>
        </div>
        <div class="grid grid-cols-7 gap-0.5 text-center text-[11px] text-muted-foreground mb-1">
          <span v-for="w in weekHeaders" :key="w">{{ w }}</span>
        </div>
        <div class="grid grid-cols-7 gap-0.5">
          <template v-for="cell in cells" :key="cell.iso">
            <span v-if="cell.day === null" class="size-7" />
            <button
              v-else
              type="button"
              :class="
                cn(
                  'size-7 rounded-md text-xs tabular-nums transition-colors cursor-pointer hover:bg-accent',
                  modelValue === cell.iso
                    ? 'bg-primary text-primary-foreground font-semibold hover:bg-primary'
                    : 'text-foreground',
                )
              "
              @click="selectDay(cell.iso)"
            >
              {{ cell.day }}
            </button>
          </template>
        </div>
        <div class="mt-2 flex items-center justify-between border-t border-border pt-2">
          <Button variant="ghost" size="xs" @click="selectToday">今天</Button>
          <Button v-if="modelValue" variant="ghost" size="xs" @click="clear">清空</Button>
        </div>
      </PopoverContent>
    </Popover>
  </div>
</template>
