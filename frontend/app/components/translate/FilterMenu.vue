<template>
  <UPopover :open="open" @update:open="emit('update:open', $event)">
    <UButton
      icon="i-lucide-list-filter"
      :label="buttonLabel"
      size="sm"
      :color="modelValue === 'all' ? 'neutral' : 'primary'"
      variant="subtle"
      :trailing-icon="open ? 'i-lucide-chevron-up' : 'i-lucide-chevron-down'"
      :aria-expanded="open"
    />

    <template #content>
      <div class="w-64 p-1.5">
        <div class="flex items-center justify-between gap-2 px-2 pb-2 pt-1">
          <span class="text-xs font-medium text-muted">{{ t('translate.filter.title') }}</span>
          <UIcon
            v-if="loading"
            name="i-lucide-loader-circle"
            class="size-3.5 animate-spin text-muted"
          />
        </div>

        <div v-if="error" class="mb-1.5 space-y-2 rounded-lg bg-error/10 px-2.5 py-2">
          <p class="text-xs text-error">{{ error }}</p>
          <UButton
            :label="t('translate.filter.retry')"
            color="error"
            variant="subtle"
            size="xs"
            @click="emit('retry')"
          />
        </div>

        <div class="space-y-0.5">
          <button
            v-for="option in options"
            :key="option.value"
            type="button"
            class="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-sm transition-colors"
            :class="
              modelValue === option.value
                ? 'bg-primary/10 font-medium text-primary'
                : 'text-default hover:bg-elevated'
            "
            :aria-pressed="modelValue === option.value"
            @click="choose(option.value)"
          >
            <UIcon
              :name="modelValue === option.value ? 'i-lucide-check' : 'i-lucide-minus'"
              class="size-3.5 shrink-0"
              :class="modelValue === option.value ? 'opacity-100' : 'opacity-0'"
            />
            <span class="min-w-0 flex-1 truncate">{{ option.label }}</span>
            <span
              class="min-w-7 text-right text-xs tabular-nums"
              :class="modelValue === option.value ? 'text-primary' : 'text-muted'"
            >
              <template v-if="optionCount(option.value) !== null">
                {{ optionCount(option.value) }}
              </template>
              <UIcon
                v-else-if="loading"
                name="i-lucide-loader-circle"
                class="size-3 animate-spin"
              />
              <span v-else>—</span>
            </span>
          </button>
        </div>

        <p v-if="counts === null && !loading && !error" class="px-2.5 pb-1 pt-2 text-[11px] text-muted">
          {{ t('translate.filter.countsHint') }}
        </p>
      </div>
    </template>
  </UPopover>
</template>

<script setup lang="ts">
import { useI18n } from '~/i18n'

const props = defineProps<{
  modelValue: string
  open: boolean
  options: { label: string; value: string }[]
  counts: Record<string, number> | null
  total: number | null
  loading: boolean
  error: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string]
  'update:open': [open: boolean]
  retry: []
}>()

const { t } = useI18n()

const activeLabel = computed(
  () => props.options.find((option) => option.value === props.modelValue)?.label ?? t('status.all')
)

const buttonLabel = computed(() =>
  props.modelValue === 'all'
    ? t('translate.filter.button')
    : t('translate.filter.buttonWithStatus', { status: activeLabel.value })
)

function optionCount(value: string): number | null {
  if (!props.counts) return null
  if (value === 'all') return props.total ?? 0
  return props.counts[value] ?? 0
}

function choose(value: string) {
  if (value !== props.modelValue) emit('update:modelValue', value)
  emit('update:open', false)
}
</script>
