<!-- Ported from resources/views/admin/customers/reviews/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VReviewEditDrawer from '../../../../admin/screens/customers/reviews/index/VReviewEditDrawer.vue'
</script>

<template>
    <Head :title="$t('admin::app.customers.reviews.index.title')" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="py-3 text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.customers.reviews.index.title') }}
    </p>
        </div>

        <v-review-edit-drawer />
</template>
