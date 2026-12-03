<script setup lang="ts">
import { AlertDialogRoot } from 'reka-ui'
defineProps<{ open?: boolean }>()
const emit = defineEmits<{ 'update:open': [value: boolean] }>()
</script>
<template>
  <AlertDialogRoot :open="open" @update:open="(v) => emit('update:open', v)">
    <slot />
  </AlertDialogRoot>
</template>
