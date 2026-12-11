<!-- Ported from resources/views/admin/marketing/promotions/cart-rules/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.marketing.promotions.cart-rules.index.title')" />

        <div class="mt-3 flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.marketing.promotions.cart-rules.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <template v-if="$can('marketing.promotions.cart_rules.create')">
    <a
                        :href="$route('admin.marketing.promotions.cart_rules.create')"
                        class="primary-button"
                    >
                        {{ $t('admin::app.marketing.promotions.cart-rules.index.create-btn') }}
    </a>
                </template>
    </div>
        </div>

        <DataTable :src="$route('admin.marketing.promotions.cart_rules.index')" />
</template>
