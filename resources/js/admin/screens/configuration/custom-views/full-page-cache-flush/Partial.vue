<!-- Ported from resources/views/admin/configuration/custom-views/full-page-cache-flush.html -->
<script setup lang="ts">
import VFullPageCacheFlush from './VFullPageCacheFlush.vue'
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))
</script>

<template>
    <v-full-page-cache-flush :depend-name="partialScope.field?.getDependFieldName?.()" />
</template>
