<!-- Ported from resources/views/admin/catalog/attributes/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.catalog.attributes.index.title')" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <!-- Title -->
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.catalog.attributes.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <template v-if="$can('catalog.attributes.create')">
    <a :href="$route('admin.catalog.attributes.create')">
                        <div class="primary-button">
                            {{ $t('admin::app.catalog.attributes.index.create-btn') }}
    </div>
                    </a>
                </template>
    </div>
        </div>

        <DataTable :src="$route('admin.catalog.attributes.index')" />
</template>
