<!-- Ported from resources/views/admin/configuration/custom-views/storage-sync.html -->
<script setup lang="ts">
import VStorageSync from './VStorageSync.vue'
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))
</script>

<template>
    <template v-if="$truthy(partialScope.storageSync?.driverSupportsSync) || $truthy((partialScope.storageSync?.isIncomplete))">
    <v-storage-sync
            :status-endpoint="$route('admin.configuration.file_management.sync_status')"
            :endpoint="$route('admin.configuration.file_management.sync')"
            :depend-name="partialScope.field?.getDependFieldName?.()"
            :depend-value="partialScope.field?.getDependFieldValue?.()"
         />

        </template>
</template>
