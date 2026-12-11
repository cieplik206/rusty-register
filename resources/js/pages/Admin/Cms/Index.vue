<!-- Ported from resources/views/admin/cms/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.cms.index.title')" />

        <div class="flex items-center justify-between">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.cms.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <!-- Export Modal -->
                <DataTableExport :src="$route('admin.cms.index')" />
                <!-- Create New Pages Button -->
                <template v-if="$can('cms.create')">
    <a
                        :href="$route('admin.cms.create')"
                        class="primary-button"
                    >
                        {{ $t('admin::app.cms.index.create-btn') }}
    </a>
                </template>
    </div>
        </div>

        <DataTable :src="$route('admin.cms.index')" />
</template>
