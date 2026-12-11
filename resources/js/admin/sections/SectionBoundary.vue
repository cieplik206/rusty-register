<!-- One section, with its diagnostic when its component is missing or fails. -->
<script setup lang="ts">
import { computed, onErrorCaptured, ref } from 'vue'

import PanelSection from './PanelSection.vue'
import { registeredSectionComponents, sectionComponent } from './registry'
import type { ResolvedSection } from './types'

const props = defineProps<{ section: ResolvedSection }>()

const failure = ref<string | null>(null)

const component = computed(() => (props.section.kind === 'component' ? sectionComponent(props.section.component) : undefined))

onErrorCaptured((error) => {
    failure.value = error instanceof Error ? error.message : String(error)
    console.error(`[rusty-register] Section "${props.section.id}" failed:`, error)
    return false
})
</script>

<template>
    <div
        v-if="failure || (section.kind === 'component' && !component)"
        role="alert"
        class="rounded-sm border border-dashed border-warning bg-warning-soft p-4 text-sm text-gray-800"
        :data-section="section.id"
        data-section-diagnostic
    >
        <p class="font-semibold">Section “{{ section.id }}” could not be shown.</p>
        <p v-if="failure" class="mt-1">Its component failed: {{ failure }}</p>
        <template v-else-if="section.kind === 'component'">
            <p class="mt-1">
                No component is registered under the key <code class="font-mono">{{ section.component }}</code>.
                Import the add-on's component in <code class="font-mono">resources/js/admin-extensions.ts</code>,
                register it with <code class="font-mono">registerSectionComponent('{{ section.component }}', …)</code>,
                and rebuild the extensions bundle (<code class="font-mono">npm run build:admin-extensions</code>).
            </p>
            <p class="mt-1 text-xs">Registered keys: {{ registeredSectionComponents().join(', ') || 'none' }}.</p>
        </template>
    </div>
    <PanelSection v-else-if="section.kind === 'panel'" :id="section.id" :panel="section.panel" />
    <div v-else :data-section="section.id">
        <component :is="component" :section-id="section.id" :mount="section.mount" :props="section.kind === 'component' ? section.props : {}" />
    </div>
</template>
