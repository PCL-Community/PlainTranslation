<template>
  <div class="space-y-3">
    <div v-if="modelValue.length === 0" class="text-sm text-muted">
      {{ t('conditions.builder.empty') }}
    </div>
    <div
      v-for="(condition, index) in modelValue"
      :key="`${condition.type}-${index}`"
      class="space-y-2 rounded-lg border border-default p-3"
    >
      <div class="flex items-center justify-between gap-2">
        <span class="text-sm font-medium text-default">{{ conditionTypeLabel(condition.type) }}</span>
        <UButton
          icon="i-lucide-trash-2"
          color="error"
          variant="ghost"
          size="xs"
          :aria-label="t('conditions.builder.remove')"
          @click="remove(index)"
        />
      </div>
      <template v-if="condition.type === 'account_age_days'">
        <UInput
          type="number"
          :model-value="condition.minDays ?? 0"
          :placeholder="t('conditions.builder.exampleDays')"
          @update:model-value="update(index, { minDays: Number($event) || 0 })"
        >
          <template #trailing>
            <span class="text-xs text-muted">{{ t('conditions.builder.daysUnit') }}</span>
          </template>
        </UInput>
      </template>
      <template v-else-if="condition.type === 'email_domain'">
        <UInput
          :model-value="condition.domain ?? ''"
          placeholder="example.com"
          @update:model-value="update(index, { domain: String($event) })"
        />
        <UFormField :label="t('conditions.builder.matchMode')">
          <USelect
            :model-value="condition.includeSubdomains ? 'subdomains' : 'exact'"
            :items="domainModeOptions"
            value-key="value"
            @update:model-value="update(index, { includeSubdomains: $event === 'subdomains' })"
          />
        </UFormField>
      </template>
      <template v-else-if="condition.type === 'github_org'">
        <UInput
          type="number"
          :model-value="condition.orgId ?? 0"
          :placeholder="t('conditions.builder.orgIdPlaceholder')"
          @update:model-value="update(index, { orgId: Number($event) || 0 })"
        />
      </template>
      <template v-else-if="condition.type === 'github_team'">
        <UInput
          type="number"
          :model-value="condition.teamId ?? 0"
          :placeholder="t('conditions.builder.teamIdPlaceholder')"
          @update:model-value="update(index, { teamId: Number($event) || 0 })"
        />
      </template>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <USelect v-model="newType" :items="typeOptions" value-key="value" class="min-w-44" />
      <UButton
        icon="i-lucide-plus"
        :label="t('conditions.builder.add')"
        color="neutral"
        variant="subtle"
        @click="add"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import type { RuleCondition } from '~/types/api'
import { useI18n } from '~/i18n'
import { conditionTypeLabel, emptyCondition } from '~/utils/conditions'

const props = defineProps<{
  modelValue: RuleCondition[]
}>()

const emit = defineEmits<{
  'update:modelValue': [value: RuleCondition[]]
}>()

const { t } = useI18n()

const newType = ref<RuleCondition['type']>('account_age_days')

const typeOptions = computed(() => [
  { label: t('conditions.types.accountAgeDays'), value: 'account_age_days' },
  { label: t('conditions.types.emailDomain'), value: 'email_domain' },
  { label: t('conditions.types.githubOrg'), value: 'github_org' },
  { label: t('conditions.types.githubTeam'), value: 'github_team' }
])

const domainModeOptions = computed(() => [
  { label: t('conditions.builder.exact'), value: 'exact' },
  { label: t('conditions.builder.subdomains'), value: 'subdomains' }
])

function add() {
  emit('update:modelValue', [...props.modelValue, emptyCondition(newType.value)])
}

function remove(index: number) {
  const next = props.modelValue.slice()
  next.splice(index, 1)
  emit('update:modelValue', next)
}

function update(index: number, patch: Partial<RuleCondition>) {
  emit(
    'update:modelValue',
    props.modelValue.map((item, i) => (i === index ? { ...item, ...patch } : item))
  )
}
</script>
