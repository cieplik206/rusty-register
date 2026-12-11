<!-- Ported from resources/views/admin/marketing/promotions/cart-rules/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCartRuleCouponsSection from '../../../../../admin/screens/marketing/promotions/cart-rules/edit/VCartRuleCouponsSection.vue'
import VCartRuleEditForm from '../../../../../admin/screens/marketing/promotions/cart-rules/edit/VCartRuleEditForm.vue'
</script>

<template>
    <Head :title="$t('admin::app.marketing.promotions.cart-rules.edit.title')" />

        <AdminForm :action="$route('admin.marketing.promotions.cart_rules.update', $page.props.cartRule?.id)" method="PUT" enctype="multipart/form-data" id="update-cart-rule" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="mt-3 flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.marketing.promotions.cart_rules.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.back-btn') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="button"
                        class="primary-button"
                        onclick="document.getElementById('update-cart-rule').submit()"
                    >
                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.save-btn') }}
    </button>
                </div>
            </div>

            <!-- Vue Component -->
            <v-cart-rule-edit-form />

        </AdminForm>

        <div class="mt-2.5 flex gap-2.5 max-xl:flex-wrap">
            <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">
                <v-cart-rule-coupons-section />
            </div>

            <div class="w-90 max-w-full max-sm:hidden"></div>
        </div>
</template>
