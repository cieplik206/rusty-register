<!-- Ported from resources/views/admin/sales/refunds/view.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import IncludeSalesAddress from '../../../../admin/screens/sales/address/Partial.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.refunds.view.title', { 'refund_id': $page.props.refund?.id })" />

        <!-- Page Title -->

        <!-- Page Header -->
        <div class="grid pt-3">
            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold leading-6 text-gray-800 dark:text-white">
                    {{ $t('admin::app.sales.refunds.view.title', { 'refund_id': $page.props.refund?.id }) }}
    </p>

                <!-- Back Button -->
                <div class="flex items-center gap-x-2.5">
                    <a
                        :href="$route('admin.sales.refunds.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.account.edit.back-btn') }}
    </a>
                </div>
            </div>
        </div>

        <!-- Body Content -->
        <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
            <!-- Left sub-component -->
            <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">
                <!-- General -->
                <div class="box-shadow rounded-sm bg-white dark:bg-gray-900">
                    <p class="mb-4 p-4 text-base font-semibold text-gray-800 dark:text-white">
                        {{ $t('admin::app.sales.refunds.view.product-ordered') }} ({{ (((($page.props.refund !== undefined) && !($page.props.refund == null)) && ($page.props.refund?.items !== undefined)) && !($page.props.refund?.items == null) ? ($len($page.props.refund?.items) ?? 0) : 0) }})
                    </p>

                    <!-- Products List -->
                    <div class="grid">
                        <template v-for="(item, idx1) in $values($page.props.refund?.items)" :key="idx1">
    <div class="flex justify-between gap-2.5 border-b border-slate-300 px-4 py-6 dark:border-gray-800">
                                <div class="flex gap-2.5">
                                    <template v-if="$truthy(item?.product?.base_image_url)">
    <img
                                            class="relative h-15 max-h-15 w-full max-w-15 rounded-sm"
                                            :src="item?.product?.base_image_url"
                                        >
                                    </template><template v-else>
    <div class="relative h-15 max-h-15 w-full max-w-15 rounded-sm border border-dashed border-gray-300 dark:border-gray-800 dark:mix-blend-exclusion dark:invert">
                                            <img :src="$asset('images/product-placeholders/front.svg')">

                                            <p class="absolute bottom-1.5 w-full text-center text-[6px] font-semibold text-gray-400">
                                                {{ $t('admin::app.sales.invoices.view.product-image') }}
    </p>
                                        </div>
                                    </template>
                                    <!-- Product Name -->
                                    <div class="grid place-content-start gap-1.5">
                                        <p
                                            class="break-all text-base font-semibold text-gray-800 dark:text-white"

                                        >
                                            {{ item?.name }}
                                        </p>

                                        <!-- Product Attribute Details -->
                                        <div class="flex flex-col place-items-start gap-1.5">
                                            <template v-if="(item?.additional?.['attributes'] !== undefined) && !(item?.additional?.['attributes'] == null)">
    <template v-for="(attribute, idx2) in $values(item?.additional?.['attributes'])" :key="idx2">
    <p
                                                        class="text-gray-600 dark:text-gray-300"

                                                    >
                                                        <template v-if="!((attribute?.['attribute_type'] !== undefined) && !(attribute?.['attribute_type'] == null)) || (attribute?.['attribute_type'] != 'file')">                                                        {{ attribute?.['attribute_name'] }} : {{ attribute?.['option_label'] }}
                                                        </template><template v-else>                                                        {{ attribute?.['attribute_name'] }} :

                                                            <a
                                                                :href="$storageUrl(attribute?.['option_label'])"
                                                                class="text-blue-600 hover:underline"
                                                                :download="$basename(attribute?.['option_label'])"
                                                            >
                                                                {{ $basename(attribute?.['option_label']) }}
                                                            </a>
                                                        </template>
    </p>
                                                </template>
    </template>
    </div>

                                        <!-- Product SKU -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.refunds.view.sku', { 'sku': item?.ordered_item?.sku }) }}
    </p>

                                        <!-- Product QTY -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.refunds.view.qty', { 'qty': item?.qty }) }}
    </p>
                                    </div>
                                </div>

                                <!-- Product Price Section -->
                                <div class="grid place-content-start gap-1">
                                    <div class="">
                                        <p class="flex items-center justify-end gap-x-1 text-base font-semibold text-gray-800 dark:text-white">
                                            {{ $core.formatBasePrice((($number(item?.base_total) + $number(item?.base_tax_amount)) - $number(item?.base_discount_amount))) }}
                                        </p>
                                    </div>

                                    <div class="flex flex-col place-items-start items-end gap-1.5">
                                        <!-- Base Total -->
                                        <template v-if="$core.getConfigData('sales.taxes.sales.display_prices') == 'including_tax'">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.refunds.view.price', { 'price': $core.formatBasePrice(item?.base_price_incl_tax) }) }}
    </p>
                                        </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_prices') == 'both'">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.refunds.view.price-excl-tax', { 'price': $core.formatBasePrice(item?.base_price) }) }}
    </p>

                                            <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.refunds.view.price-incl-tax', { 'price': $core.formatBasePrice(item?.base_price_incl_tax) }) }}
    </p>
                                        </template><template v-else>
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.refunds.view.price', { 'price': $core.formatBasePrice(item?.base_price) }) }}
    </p>
                                        </template>
                                        <!-- Base Tax Amount -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.refunds.view.tax-amount', { 'tax_amount': $core.formatBasePrice(item?.base_tax_amount) }) }}
    </p>

                                        <!-- Base Discount Amount -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.refunds.view.base-discounted-amount', { 'base_discounted_amount': $core.formatBasePrice(item?.base_discount_amount) }) }}
    </p>

                                        <!-- Base Sub Total Amount -->
                                        <template v-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'including_tax'">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.refunds.view.sub-total-amount', { 'discounted_amount': $core.formatBasePrice(item?.base_total_incl_tax) }) }}
    </p>
                                        </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'both'">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.refunds.view.sub-total-amount-excl-tax', { 'discounted_amount': $core.formatBasePrice(item?.base_total) }) }}
    </p>

                                            <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.refunds.view.sub-total-amount-incl-tax', { 'discounted_amount': $core.formatBasePrice(item?.base_total_incl_tax) }) }}
    </p>
                                        </template><template v-else>
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.refunds.view.sub-total-amount', { 'discounted_amount': $core.formatBasePrice(item?.base_total) }) }}
    </p>
                                        </template>
    </div>
                                </div>
                            </div>
                        </template>
    </div>

                    <!-- Subtotal / Grand Total od the page -->
                    <div class="mt-4 flex w-full justify-end gap-2.5 p-4">
                        <div class="flex flex-col gap-y-1.5">
                            <template v-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'both'">
    <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.refunds.view.sub-total-excl-tax') }}
    </p>

                                <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.refunds.view.sub-total-incl-tax') }}
    </p>
                            </template><template v-else>
    <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.refunds.view.sub-total') }}
    </p>
                            </template>
                            <template v-if="$page.props.refund?.base_shipping_amount > 0">
    <template v-if="$core.getConfigData('sales.taxes.sales.display_shipping_amount') == 'both'">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.refunds.view.shipping-handling-excl-tax') }}
    </p>

                                    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.refunds.view.shipping-handling-incl-tax') }}
    </p>
                                </template><template v-else>
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.refunds.view.shipping-handling') }}
    </p>
                                </template>
    </template>
                            <template v-if="$page.props.refund?.base_tax_amount > 0">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.refunds.view.tax') }}
    </p>
                            </template>
                            <template v-if="$page.props.refund?.base_discount_amount > 0">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.refunds.view.discounted-amount') }}
    </p>
                            </template>
                            <p class="leading-5! text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.refunds.view.adjustment-refund') }}
    </p>

                            <p class="leading-5! text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.refunds.view.adjustment-fee') }}
    </p>

                            <p class="text-base font-semibold leading-5! text-gray-800 dark:text-white">
                                {{ $t('admin::app.sales.refunds.view.grand-total') }}
    </p>
                        </div>

                        <div class="flex flex-col gap-y-1.5">
                            <!-- Base Sub Total -->
                            <template v-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'including_tax'">
    <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.refund?.base_sub_total_incl_tax) }}
                                </p>
                            </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'both'">
    <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.refund?.base_sub_total) }}
                                </p>

                                <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.refund?.base_sub_total_incl_tax) }}
                                </p>
                            </template><template v-else>
    <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.refund?.base_sub_total) }}
                                </p>
                            </template>
                            <!-- Base Shipping Amount -->
                            <template v-if="$page.props.refund?.base_shipping_amount > 0">
    <template v-if="$core.getConfigData('sales.taxes.sales.display_shipping_amount') == 'including_tax'">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $core.formatBasePrice($page.props.refund?.base_shipping_amount_incl_tax) }}
                                    </p>
                                </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_shipping_amount') == 'both'">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $core.formatBasePrice($page.props.refund?.base_shipping_amount) }}
                                    </p>

                                    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $core.formatBasePrice($page.props.refund?.base_shipping_amount_incl_tax) }}
                                    </p>
                                </template><template v-else>
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $core.formatBasePrice($page.props.refund?.base_shipping_amount) }}
                                    </p>
                                </template>
    </template>
                            <!-- Base Tax Amount -->
                            <template v-if="$page.props.refund?.base_tax_amount > 0">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.refund?.base_tax_amount) }}
                                </p>
                            </template>
                            <!-- Base Discount Amount -->
                            <template v-if="$page.props.refund?.base_discount_amount > 0">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.refund?.base_discount_amount) }}
                                </p>
                            </template>
                            <!-- Base Adjustment Refund -->
                            <p class="leading-5! text-gray-600 dark:text-gray-300">
                                {{ $core.formatBasePrice($page.props.refund?.base_adjustment_refund) }}
                            </p>

                            <!-- Base Adjustment Fee -->
                            <p class="leading-5! text-gray-600 dark:text-gray-300">
                                {{ $core.formatBasePrice($page.props.refund?.base_adjustment_fee) }}
                            </p>

                            <!-- Base Grand Total -->
                            <p class="text-base font-semibold leading-5! text-gray-800 dark:text-white">
                                {{ $core.formatBasePrice($page.props.refund?.base_grand_total) }}
                            </p>
                        </div>
                    </div>
                </div>
            </div>

            <!-- Right sub-component -->
            <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">
                <!-- Account Information -->
                <template v-if="$truthy(($page.props.refund?.order)?.billing_address) || $truthy(($page.props.refund?.order)?.shipping_address)">
    <Accordion :slot-attrs="{ 'content': {} }"><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.refunds.view.account-information') }}
    </p>
                        </template><template #content>
                            <!-- Account Info -->
                            <div class="flex flex-col pb-4">
                                <!-- Customer Full Name -->
                                <p
                                    class="font-semibold text-gray-800 dark:text-white"

                                >
                                    {{ $page.props.refund?.order?.customer_full_name }}
                                </p>

                                <!-- Customer Email -->
                                <p
                                    class="text-gray-600 dark:text-gray-300"

                                >
                                    {{ $page.props.refund?.order?.customer_email }}
                                </p>
                            </div>

                            <!-- Billing Address -->
                            <template v-if="$truthy(($page.props.refund?.order)?.billing_address)">
    <span class="block w-full border-b dark:border-gray-800"></span>

                                <!-- Billing Address -->
                                <div class="flex items-center justify-between">
                                    <p class="py-4 text-base font-semibold text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.refunds.view.billing-address') }}
    </p>
                                </div>

                                <IncludeSalesAddress :scope="{ address: (($page.props.refund?.order)?.billing_address), order: ($page.props.refund?.order) }" />
    </template>
                            <!-- Shipping Address -->
                            <template v-if="$truthy(($page.props.refund?.order)?.shipping_address)">
    <span class="mt-4 block w-full border-b dark:border-gray-800"></span>

                                <div class="flex items-center justify-between">
                                    <p class="py-4 text-base font-semibold text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.refunds.view.shipping-address') }}
    </p>
                                </div>

                                <IncludeSalesAddress :scope="{ address: (($page.props.refund?.order)?.shipping_address), order: ($page.props.refund?.order) }" />
    </template>
    </template>

                    </Accordion>
    </template>
                <!-- Order Information -->
                <Accordion><template #header>
                        <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                            {{ $t('admin::app.sales.refunds.view.order-information') }}
    </p>
                    </template><template #content>
                        <div class="flex w-full gap-2.5">
                            <!-- Order Info Left Section  -->
                            <div class="flex flex-col gap-y-1.5">
                                <template v-for="(item, idx1) in $values(['order-id', 'order-date', 'order-status', 'order-channel'])" :key="idx1">
    <p class="font-semibold text-gray-600 dark:text-gray-300">
                                        {{ $t($cat('admin::app.sales.refunds.view.', item)) }}
    </p>
                                </template>
    </div>

                            <!-- Order Info Right Section  -->
                            <div class="flex flex-col gap-y-1.5">
                                <p class="font-semibold text-gray-600 dark:text-gray-300">
                                    <a
                                        :href="$route('admin.sales.orders.view', ($page.props.refund?.order)?.id)"
                                        class="text-blue-600"
                                    >
                                        #{{ ($page.props.refund?.order)?.increment_id }}
                                    </a>
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $core.formatDate(($page.props.refund?.order)?.created_at, 'Y-m-d H:i:s') }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ ($page.props.refund?.order)?.status_label }}
                                </p>

                                <p
                                    class="text-gray-600 dark:text-gray-300"

                                >
                                    {{ ($page.props.refund?.order)?.channel_name }}
                                </p>
                            </div>
                        </div>
                    </template>

                </Accordion>
                 <!-- Payment Information -->
                 <Accordion><template #header>
                        <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                            {{ $t('admin::app.sales.refunds.view.payment-information') }}
    </p>
                    </template><template #content>
                        <div class="flex w-full gap-2.5">
                            <!-- Payment Information Left Section  -->
                            <div class="flex flex-col gap-y-1.5">
                                <template v-for="(item, idx1) in $values(['payment-method', 'shipping-method', 'currency', 'shipping-price'])" :key="idx1">
    <p class="font-semibold text-gray-600 dark:text-gray-300">
                                        {{ $t($cat('admin::app.sales.refunds.view.', item)) }}
    </p>
                                </template>
    </div>

                            <!-- Payment Information Right Section  -->
                            <div class="flex flex-col gap-y-1.5">
                                <p class="text-gray-600 dark:text-gray-300">
                                    <a :href="$route('admin.sales.orders.view', ($page.props.refund?.order)?.id)">
                                        {{ $core.getConfigData($cat('sales.payment_methods.', ($page.props.refund?.order)?.payment?.method, '.title')) }}
                                    </a>
                                </p>

                                <p
                                    class="text-gray-600 dark:text-gray-300"

                                >
                                    {{ ((((($page.props.refund?.order) !== undefined) && !(($page.props.refund?.order) == null)) && (($page.props.refund?.order)?.shipping_title !== undefined)) && !(($page.props.refund?.order)?.shipping_title == null) ? ($page.props.refund?.order)?.shipping_title : 'N/A') }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ ($page.props.refund?.order)?.order_currency_code }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice(['including_tax', 'both'].includes($core.getConfigData('sales.taxes.sales.display_shipping_amount') as string) ? ($page.props.refund?.order)?.base_shipping_amount_incl_tax : ($page.props.refund?.order)?.base_shipping_amount) }}
                                </p>
                            </div>
                        </div>
                    </template>

                </Accordion>
    </div>
        </div>
</template>
