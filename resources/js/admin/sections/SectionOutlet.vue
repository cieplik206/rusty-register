<!--
    `SectionOutlet`: the sections the server resolved for one mount point, in the server's order.
    Zero sections render nothing. A declarative section is drawn by `PanelSection`; a component
    section by the component the shop registered under its key. A key nobody registered, or a
    component that throws, is shown as a diagnostic card in its place, and the rest of the page
    keeps working.
-->
<script setup lang="ts">
import SectionBoundary from './SectionBoundary.vue'
import type { ResolvedSection } from './types'

defineProps<{ mount: string; sections?: ResolvedSection[] | null }>()
</script>

<template>
    <div v-if="sections?.length" class="grid gap-2.5" :data-mount="mount">
        <SectionBoundary v-for="section in sections" :key="section.id" :section="section" />
    </div>
</template>
