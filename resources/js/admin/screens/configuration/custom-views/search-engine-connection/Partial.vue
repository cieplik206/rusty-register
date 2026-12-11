<!-- Ported from resources/views/admin/configuration/custom-views/search-engine-connection.html -->
<script setup lang="ts">
import VSearchEngineConnection from './VSearchEngineConnection.vue'
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))
</script>

<template>
    <v-search-engine-connection
        :initial="JSON.stringify(((partialScope.searchEngines?.[partialScope.child?.getKey?.()])?.verdict))"
        :endpoint="$route('admin.configuration.search_engines.test_connection', (partialScope.searchEngines?.[partialScope.child?.getKey?.()])?.value)"
        :prefix="($cat(partialScope.field?.getNameField?.(partialScope.child?.getKey?.()), '['))"
     />
</template>
