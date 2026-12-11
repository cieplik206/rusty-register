<!-- Ported from resources/views/admin/marketing/communications/subscribers/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VSubscribers from '../../../../../admin/screens/marketing/communications/subscribers/index/VSubscribers.vue'
</script>

<template>
    <Head :title="$t('admin::app.marketing.communications.subscribers.index.title')" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.marketing.communications.subscribers.index.title') }}
    </p>
        </div>

        <v-subscribers />
</template>
