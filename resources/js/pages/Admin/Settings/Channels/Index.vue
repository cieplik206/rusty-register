<!-- Ported from resources/views/admin/settings/channels/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.settings.channels.index.title')" />

        <!-- Page Title -->

        <div class="flex items-center justify-between">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.settings.channels.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <!-- Create New Channel Button -->
                <template v-if="$can('settings.channels.create')">
    <a
                        :href="$route('admin.settings.channels.create')"
                        class="primary-button"
                    >
                        {{ $t('admin::app.settings.channels.index.create-btn') }}
    </a>
                </template>
    </div>
        </div>

        <DataTable :src="$route('admin.settings.channels.index')" />
</template>
