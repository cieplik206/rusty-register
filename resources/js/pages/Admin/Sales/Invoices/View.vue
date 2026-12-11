<!-- Ported from resources/views/admin/sales/invoices/view.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import IncludeSalesAddress from '../../../../admin/screens/sales/address/Partial.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.invoices.view.title', { 'invoice_id': (((($page.props.invoice !== undefined) && !($page.props.invoice == null)) && ($page.props.invoice?.increment_id !== undefined)) && !($page.props.invoice?.increment_id == null) ? $page.props.invoice?.increment_id : $page.props.invoice?.id) })" />

        <!-- Main Body -->
        <div class="grid">
            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">

                <p class="text-xl font-bold leading-6 text-gray-800 dark:text-white">
                    {{ $t('admin::app.sales.invoices.view.title', { 'invoice_id': (((($page.props.invoice !== undefined) && !($page.props.invoice == null)) && ($page.props.invoice?.increment_id !== undefined)) && !($page.props.invoice?.increment_id == null) ? $page.props.invoice?.increment_id : $page.props.invoice?.id) }) }}
                    <span :class="`${$page.props.invoice?.status_label_class} mx-1.5 text-sm`">
                        {{ $page.props.invoice?.status_label }}
                    </span>
                </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.sales.invoices.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.account.edit.back-btn') }}
    </a>
                </div>
            </div>
        </div>

        <!-- Filter row -->
        <div class="flex items-center justify-between gap-4 mt-7 max-md:flex-wrap">
            <div class="flex flex-wrap items-center gap-x-1 gap-y-2">

                <a
                    :href="$route('admin.sales.invoices.print', $page.props.invoice?.id)"
                    class="inline-flex w-full max-w-max cursor-pointer items-center justify-between gap-x-2 px-1 py-1.5 text-center font-semibold text-gray-600 transition-all hover:rounded-md hover:bg-gray-200 dark:text-gray-300 dark:hover:bg-gray-800"
                >
                    <span class="text-2xl icon-printer"></span>

                    {{ $t('admin::app.sales.invoices.view.print') }}
    </a>

                <!-- Send Duplicate Invoice Modal -->
                <div>
                    <button
                        type="button"
                        class="inline-flex w-full max-w-max cursor-pointer items-center justify-between gap-x-2 px-1 py-1.5 text-center font-semibold text-gray-600 transition-all hover:rounded-md hover:bg-gray-200 dark:text-gray-300 dark:hover:bg-gray-800"
                        @click="$refs.groupCreateModal.open()"
                    >
                        <span class="text-2xl icon-mail"></span>

                        {{ $t('admin::app.sales.invoices.view.send-duplicate-invoice') }}
    </button>

                    <AdminForm :action="$route('admin.sales.invoices.send_duplicate_email', $page.props.invoice?.id)" v-slot="{ meta, errors, setValues, setFieldError }">
                        <!-- Create Group Modal -->
                        <Dialog ref="groupCreateModal"><template #header>
                                <p class="text-lg font-bold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.sales.invoices.view.send-duplicate-invoice') }}
    </p>
                            </template><template #content>
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.sales.invoices.view.email') }}
    </FormLabel>
                                    <FormControl type="email" id="email" name="email" rules="required|email" :value="$page.props.invoice?.order?.customer_email" :label="$t('admin::app.sales.invoices.view.email')" />
                                    <FormError control-name="email" />
    </FormField>
    </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="button" class="primary-button" :title="$t('admin::app.sales.invoices.view.send')" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </AdminForm>
    </div>

            </div>
        </div>

        <!-- body content -->
        <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
            <!-- Left sub-component -->
            <div class="flex flex-col flex-1 gap-2 max-xl:flex-auto">
                <!-- Invoice Item Section -->
                <div class="bg-white rounded-sm box-shadow dark:bg-gray-900">
                    <p class="p-4 mb-4 text-base font-semibold text-gray-800 dark:text-white">
                        {{ $t('admin::app.sales.invoices.view.invoice-items') }} ({{ $len($page.props.invoice?.items) }})
                    </p>

                    <div class="grid">
                        <!-- Invoice Item Details-->
                        <template v-for="(item, idx1) in $values($page.props.invoice?.items)" :key="idx1">
    <div class="flex justify-between gap-2.5 border-b border-slate-300 px-4 py-6 dark:border-gray-800">
                                <div class="flex gap-2.5">
                                    <!-- Product Image -->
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
                                        <!-- Item Name -->
                                        <p
                                            class="text-base font-semibold text-gray-800 break-all dark:text-white"

                                        >
                                            {{ item?.name }}
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.invoices.view.amount-per-unit', { 'amount': $core.formatBasePrice(item?.base_price), 'qty': item?.qty }) }}
    </p>

                                        <div class="flex flex-col place-items-start gap-1.5">
                                            <template v-if="(item?.additional?.['attributes'] !== undefined) && !(item?.additional?.['attributes'] == null)">
    <!-- Item Additional Details -->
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
                                            <!--SKU -->
                                            <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.invoices.view.sku', { 'sku': item?.ordered_item?.sku }) }}
    </p>

                                            <!-- Quantity -->
                                            <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.invoices.view.qty', { 'qty': item?.qty }) }}
    </p>
                                        </div>
                                    </div>
                                </div>

                                <div class="grid gap-1 place-content-start">
                                    <!-- Item Grand Total -->
                                    <p class="flex items-center justify-end text-base font-semibold text-gray-800 gap-x-1 dark:text-white">
                                        {{ $core.formatBasePrice((($number(item?.base_total) + $number(item?.base_tax_amount)) - $number(item?.base_discount_amount))) }}
                                    </p>

                                    <!-- Item Base Price -->
                                    <div class="flex flex-col place-items-start items-end gap-1.5">
                                        <template v-if="$core.getConfigData('sales.taxes.sales.display_prices') == 'including_tax'">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.invoices.view.price', { 'price': $core.formatBasePrice(item?.base_price_incl_tax) }) }}
    </p>
                                        </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_prices') == 'both'">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.invoices.view.price-excl-tax', { 'price': $core.formatBasePrice(item?.base_price) }) }}
    </p>

                                            <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.invoices.view.price-incl-tax', { 'price': $core.formatBasePrice(item?.base_price_incl_tax) }) }}
    </p>
                                        </template><template v-else>
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.invoices.view.price', { 'price': $core.formatBasePrice(item?.base_price) }) }}
    </p>
                                        </template>
                                        <!-- Item Tax Amount -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.invoices.view.tax', { 'tax': $core.formatBasePrice(item?.base_tax_amount) }) }}
    </p>

                                        <!-- Item Discount -->
                                        <template v-if="$page.props.invoice?.base_discount_amount > 0">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.invoices.view.discount', { 'discount': $core.formatBasePrice(item?.base_discount_amount) }) }}
    </p>
                                        </template>
                                        <!-- Item Sub-Total -->
                                        <template v-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'including_tax'">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.invoices.view.sub-total', { 'sub_total': $core.formatBasePrice(item?.base_total_incl_tax) }) }}
    </p>
                                        </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'both'">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.invoices.view.sub-total-excl-tax', { 'sub_total': $core.formatBasePrice(item?.base_total) }) }}
    </p>

                                            <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.invoices.view.sub-total-incl-tax', { 'sub_total': $core.formatBasePrice(item?.base_total_incl_tax) }) }}
    </p>
                                        </template><template v-else>
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.invoices.view.sub-total', { 'sub_total': $core.formatBasePrice(item?.base_total) }) }}
    </p>
                                        </template>
    </div>
                                </div>
                            </div>
                        </template>
    </div>

                    <!--Sale Summary -->
                    <div class="mt-4 flex w-full justify-end gap-2.5 p-4">
                        <div class="flex flex-col gap-y-1.5">
                            <template v-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'both'">
    <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.invoices.view.sub-total-summary-excl-tax') }}
    </p>

                                <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.invoices.view.sub-total-summary-incl-tax') }}
    </p>
                            </template><template v-else>
    <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.invoices.view.sub-total-summary') }}
    </p>
                            </template>
                            <template v-if="$core.getConfigData('sales.taxes.sales.display_shipping_amount') == 'both'">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.invoices.view.shipping-and-handling-excl-tax') }}
    </p>

                                <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.invoices.view.shipping-and-handling-incl-tax') }}
    </p>
                            </template><template v-else>
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.invoices.view.shipping-and-handling') }}
    </p>
                            </template>
                            <p class="leading-5! text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.invoices.view.summary-tax') }}
    </p>

                            <template v-if="$page.props.invoice?.base_discount_amount > 0">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.invoices.view.summary-discount') }}
    </p>
                            </template>
                            <p class="text-base font-semibold leading-5! text-gray-800 dark:text-white">
                                {{ $t('admin::app.sales.invoices.view.grand-total') }}
    </p>
                        </div>

                        <div class="flex flex-col gap-y-1.5">
                            <!-- Subtotal -->
                            <template v-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'including_tax'">
    <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.invoice?.base_sub_total_incl_tax) }}
                                </p>
                            </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'both'">
    <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.invoice?.base_sub_total) }}
                                </p>

                                <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.invoice?.base_sub_total_incl_tax) }}
                                </p>
                            </template><template v-else>
    <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.invoice?.base_sub_total) }}
                                </p>
                            </template>
                            <!-- Shipping and Handling -->
                            <template v-if="$core.getConfigData('sales.taxes.sales.display_shipping_amount') == 'including_tax'">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.invoice?.base_shipping_amount_incl_tax) }}
                                </p>
                            </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_shipping_amount') == 'both'">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.invoice?.base_shipping_amount) }}
                                </p>

                                <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.invoice?.base_shipping_amount_incl_tax) }}
                                </p>
                            </template><template v-else>
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.invoice?.base_shipping_amount) }}
                                </p>
                            </template>
                            <!-- Tax -->
                            <p class="leading-5! text-gray-600 dark:text-gray-300">
                                {{ $core.formatBasePrice($page.props.invoice?.base_tax_amount) }}
                            </p>

                            <!-- Discount -->
                            <template v-if="$page.props.invoice?.base_discount_amount > 0">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                    {{ $core.formatBasePrice($page.props.invoice?.base_discount_amount) }}
                                </p>
                            </template>
                            <!-- Grand Total -->
                            <p class="text-base font-semibold leading-5! text-gray-800 dark:text-white">
                                {{ $core.formatBasePrice($page.props.invoice?.base_grand_total) }}
                            </p>
                        </div>
                    </div>
                </div>
            </div>

            <!-- Right sub-component -->
            <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">
                <!-- component 1 -->
                <Accordion :slot-attrs="{ 'content': {} }"><template #header>
                        <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                            {{ $t('admin::app.sales.invoices.view.customer') }}
    </p>
                    </template><template #content>
                        <div :class="`flex flex-col ${($truthy(($page.props.invoice?.order)?.billing_address) ? 'pb-4' : '')}`">
                            <p
                                class="font-semibold text-gray-800 dark:text-white"

                            >
                                {{ $page.props.invoice?.order?.customer_full_name }}
                            </p>

                            <p class="text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.invoices.view.customer-email', { 'email': $page.props.invoice?.order?.customer_email }) }}
    </p>

                        </div>

                        <template v-if="$truthy(($page.props.invoice?.order)?.billing_address) || $truthy(($page.props.invoice?.order)?.shipping_address)">
    <!-- Billing Address -->
                            <template v-if="$truthy(($page.props.invoice?.order)?.billing_address)">
    <div :class="($truthy(($page.props.invoice?.order)?.shipping_address) ? 'pb-4' : '')">
                                    <span class="block w-full border-b dark:border-gray-800"></span>

                                    <div class="flex items-center justify-between">
                                        <p class="py-4 text-base font-semibold text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.invoices.view.billing-address') }}
    </p>
                                    </div>

                                    <IncludeSalesAddress :scope="{ address: (($page.props.invoice?.order)?.billing_address), order: ($page.props.invoice?.order) }" />

                                </div>
                            </template>
                            <!-- Shipping Address -->
                            <template v-if="$truthy(($page.props.invoice?.order)?.shipping_address)">
    <span class="block w-full border-b dark:border-gray-800"></span>

                                <div class="flex items-center justify-between">
                                    <p class="py-4 text-base font-semibold text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.invoices.view.shipping-address') }}
    </p>
                                </div>

                                <IncludeSalesAddress :scope="{ address: (($page.props.invoice?.order)?.shipping_address), order: ($page.props.invoice?.order) }" />

                            </template>
    </template>
    </template>

                </Accordion>
                <!-- component 2 -->
                <Accordion><template #header>
                        <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                            {{ $t('admin::app.sales.invoices.view.order-information') }}
    </p>
                    </template><template #content>
                        <div class="flex justify-start w-full gap-5">
                            <div class="flex flex-col gap-y-1.5">
                                <template v-for="(item, idx1) in $values(['order-id', 'order-date', 'order-status', 'invoice-status', 'channel'])" :key="idx1">
    <p class="text-gray-600 dark:text-gray-300">
                                        {{ $t($cat('admin::app.sales.invoices.view.', item)) }}
    </p>
                                </template>
    </div>

                            <div class="flex flex-col gap-y-1.5">
                                <!-- Order Id -->
                                <p class="font-semibold text-blue-600 transition-all hover:underline">
                                    <a :href="$route('admin.sales.orders.view', ($page.props.invoice?.order)?.id)">#{{ ($page.props.invoice?.order)?.increment_id }}</a>
                                </p>

                                <!-- Order Date -->
                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $core.formatDate(($page.props.invoice?.order)?.created_at) }}
                                </p>

                                <!-- Order Status -->
                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ ($page.props.invoice?.order)?.status_label }}
                                </p>

                                <!-- Invoice Status -->
                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $page.props.invoice?.status_label }}
                                </p>

                                <!-- Order Channel -->
                                <p
                                    class="text-gray-600 dark:text-gray-300"

                                >
                                    {{ ($page.props.invoice?.order)?.channel_name }}
                                </p>

                            </div>
                        </div>
                    </template>

                </Accordion>
    </div>
        </div>
</template>
