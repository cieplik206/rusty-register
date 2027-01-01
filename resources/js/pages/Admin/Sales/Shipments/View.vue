<!-- Ported from resources/views/admin/sales/shipments/view.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import IncludeSalesAddress from '../../../../admin/screens/sales/address/Partial.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.shipments.view.title', { 'shipment_id': $page.props.shipment?.id })" />

        <div class="grid">
            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold leading-6 text-gray-800 dark:text-white">
                    {{ $t('admin::app.sales.shipments.view.title', { 'shipment_id': $page.props.shipment?.id }) }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.sales.shipments.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.account.edit.back-btn') }}
    </a>
                </div>
            </div>
        </div>

        <!-- body content -->
        <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
            <!-- Left sub-component -->
            <div class="flex flex-col flex-1 gap-2 max-xl:flex-auto">
                <!-- General -->
                <div class="bg-white rounded-sm box-shadow dark:bg-gray-900">
                    <p class="p-4 mb-4 text-base font-semibold text-gray-800 dark:text-white">
                        {{ $t('admin::app.sales.shipments.view.ordered-items') }} ({{ $len($page.props.shipment?.items) }})
                    </p>

                    <div class="grid">
                        <!-- Shipment Items -->
                        <template v-for="([index, item], idx1) in $entries($page.props.shipment?.items)" :key="idx1">
    <div class="flex justify-between gap-2.5 px-4 py-6">
                                <div class="flex gap-2.5">
                                    <!-- Image -->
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
                                    <div class="grid place-content-start gap-1.5">
                                        <p
                                            class="text-base font-semibold text-gray-800 break-all dark:text-white"

                                        >
                                            {{ item?.name }}
                                        </p>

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
                                            <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.shipments.view.sku', { 'sku': item?.sku }) }}
    </p>

                                            <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.shipments.view.qty', { 'qty': item?.qty }) }}
    </p>
                                        </div>
                                    </div>
                                </div>
                            </div>

                            <template v-if="index < ($len($page.props.shipment?.items) - 1)">
    <span class="block w-full border-b dark:border-gray-800"></span>
                            </template>
    </template>
    </div>
                </div>
            </div>

            <!-- Right sub-component -->
            <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">
                <!-- component 1 -->
                <Accordion :slot-attrs="{ 'content': {} }"><template #header>
                        <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                            {{ $t('admin::app.sales.shipments.view.customer') }}
    </p>
                    </template><template #content>
                        <div class="flex flex-col pb-4">
                            <!-- Customer Full Name -->
                            <p
                                class="font-semibold text-gray-800 dark:text-white"

                            >
                                {{ $page.props.shipment?.order?.customer_full_name }}
                            </p>

                            <!-- Customer Email -->
                            <p class="text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.shipments.view.email', { 'email': $page.props.shipment?.order?.customer_email }) }}
    </p>
                        </div>

                        <span class="block w-full border-b dark:border-gray-800"></span>

                        <template v-if="$truthy(($page.props.shipment?.order)?.billing_address) || $truthy(($page.props.shipment?.order)?.shipping_address)">
    <!-- Billing Address -->
                            <template v-if="$truthy(($page.props.shipment?.order)?.billing_address)">
    <div class="flex items-center justify-between">
                                    <p class="py-4 text-base font-semibold text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.shipments.view.billing-address') }}
    </p>
                                </div>

                                <IncludeSalesAddress :scope="{ address: (($page.props.shipment?.order)?.billing_address), order: ($page.props.shipment?.order) }" />
                            </template>
                            <!-- Shipping Address -->
                            <template v-if="$truthy(($page.props.shipment?.order)?.shipping_address)">
    <span class="block w-full mt-4 border-b dark:border-gray-800"></span>

                                <div class="flex items-center justify-between">
                                    <p class="py-4 text-base font-semibold text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.shipments.view.shipping-address') }}
    </p>
                                </div>

                                <IncludeSalesAddress :scope="{ address: (($page.props.shipment?.order)?.shipping_address), order: ($page.props.shipment?.order) }" />
                            </template>
    </template>
    </template>

                </Accordion>
                <!-- component 2 -->
                <Accordion><template #header>
                        <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                            {{ $t('admin::app.sales.shipments.view.order-information') }}
    </p>
                    </template><template #content>
                        <div class="flex justify-start w-full gap-5">
                            <div class="flex flex-col gap-y-1.5">
                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.shipments.view.order-id') }}
    </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.shipments.view.order-date') }}
    </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.shipments.view.order-status') }}
    </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.shipments.view.channel') }}
    </p>
                            </div>

                            <div class="flex flex-col gap-y-1.5">
                                <!-- Order Id -->
                                <p class="font-semibold text-blue-600">
                                    <a :href="$route('admin.sales.orders.view', ($page.props.shipment?.order)?.id)">
                                        #{{ ($page.props.shipment?.order)?.increment_id }}
                                    </a>
                                </p>

                                <!-- Order Date -->
                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $core.formatDate(($page.props.shipment?.order)?.created_at) }}
                                </p>

                                <!-- Order Status -->
                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ ($page.props.shipment?.order)?.status_label }}
                                </p>

                                <!-- Order Channel -->
                                <p
                                    class="text-gray-600 dark:text-gray-300"

                                >
                                    {{ ($page.props.shipment?.order)?.channel_name }}
                                </p>
                            </div>
                        </div>
                    </template>

                </Accordion>
                <!-- Component 3 -->
                <Accordion><template #header>
                        <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                            {{ $t('admin::app.sales.shipments.view.payment-and-shipping') }}
    </p>
                    </template><template #content>
                        <div class="pb-4">
                            <!-- Payment method -->
                            <p class="font-semibold text-gray-800 dark:text-white">
                                {{ $core.getConfigData($cat('sales.payment_methods.', ($page.props.shipment?.order)?.payment?.method, '.title')) }}
                            </p>

                            <p class="text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.shipments.view.payment-method') }}
    </p>

                            <!-- Currency Code -->
                            <p class="pt-4 font-semibold text-gray-800 dark:text-white">
                                {{ ($page.props.shipment?.order)?.order_currency_code }}
                            </p>

                            <p class="text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.shipments.view.currency') }}
    </p>
                        </div>

                        <!-- Horizontal Line -->
                        <span class="block w-full border-b dark:border-gray-800"></span>

                        <div class="pt-4">
                            <!-- Shipping Method -->
                            <p
                                class="font-semibold text-gray-800 dark:text-white"

                            >
                                {{ ($page.props.shipment?.order)?.shipping_title }}
                            </p>

                            <p class="text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.shipments.view.shipping-method') }}
    </p>

                            <!-- Inventory Source -->
                            <p class="pt-4 font-semibold text-gray-800 dark:text-white">
                                {{ $core.formatBasePrice(['including_tax', 'both'].includes($core.getConfigData('sales.taxes.sales.display_shipping_amount') as string) ? ($page.props.shipment?.order)?.base_shipping_amount_incl_tax : ($page.props.shipment?.order)?.base_shipping_amount) }}
                            </p>

                            <p class="text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.shipments.view.shipping-price') }}
    </p>

                            <template v-if="$truthy($page.props.shipment?.inventory_source) || $truthy($page.props.shipment?.inventory_source_name)">
    <p
                                    class="pt-4 font-semibold text-gray-800 dark:text-white"

                                >
                                    {{ ($truthy($page.props.shipment?.inventory_source) ? $page.props.shipment?.inventory_source?.name : $page.props.shipment?.inventory_source_name) }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.shipments.view.inventory-source') }}
    </p>
                            </template>
                            <template v-if="$truthy($page.props.shipment?.carrier_title)">
    <p
                                    class="pt-4 font-semibold text-gray-800 dark:text-white"

                                >
                                    {{ $page.props.shipment?.carrier_title }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.shipments.view.carrier-title') }}
    </p>
                            </template>
                            <template v-if="$truthy($page.props.shipment?.track_number)">
    <p
                                    class="pt-4 font-semibold text-gray-800 dark:text-white"

                                >
                                    {{ $page.props.shipment?.track_number }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.shipments.view.tracking-number') }}
    </p>
                            </template>
    </div>
                    </template>

                </Accordion>
    </div>
        </div>
</template>
