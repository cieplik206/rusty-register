<!-- hand-maintained, ported from resources/views/admin/sales/orders/view.html -->
<script setup lang="ts">
import Button from '@admin/components/ui/Button.vue'
import DetailPage from '@admin/components/page/DetailPage.vue'
import IncludeSalesAddress from '../../../../admin/screens/sales/address/Partial.vue'
import IncludeSalesInvoicesCreate from '../../../../admin/screens/sales/invoices/create/Partial.vue'
import IncludeSalesRefundsCreate from '../../../../admin/screens/sales/refunds/create/Partial.vue'
import IncludeSalesShipmentsCreate from '../../../../admin/screens/sales/shipments/create/Partial.vue'
</script>

<template>
    <DetailPage
        :title="$t('admin::app.sales.orders.view.title', { order_id: $page.props.order?.increment_id })"
        :back-url="$route('admin.sales.orders.index')"
    >
        <template #badges>
            <span :class="`label-${$page.props.order?.status} text-sm mx-1.5`">
                {{ $t($cat('admin::app.sales.orders.view.', $page.props.order?.status)) }}
            </span>
        </template>
        <template #toolbar>
        <div class="mt-5 flex-wrap items-center justify-between gap-x-1 gap-y-2">
            <div class="flex gap-1.5">

                <template v-if="($truthy($page.props.order?.can_reorder) && $can('sales.orders.create')) && $truthy($core.getConfigData('sales.order_settings.reorder.admin'))">
    <a
                        :href="$route('admin.sales.orders.reorder', $page.props.order?.id)"
                        class="transparent-button px-1 py-1.5 hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        <span class="icon-cart text-2xl"></span>

                        {{ $t('admin::app.sales.orders.view.reorder') }}
    </a>
                </template>
                <template v-if="($truthy($page.props.order?.can_invoice) && $can('sales.invoices.create'))">
    <IncludeSalesInvoicesCreate />
    </template>
                <template v-if="$truthy($page.props.order?.can_ship) && $can('sales.shipments.create')">
    <IncludeSalesShipmentsCreate />
    </template>
                <template v-if="$truthy($page.props.order?.can_refund) && $can('sales.refunds.create')">
    <IncludeSalesRefundsCreate />
    </template>
                <template v-if="$truthy($page.props.order?.can_cancel_forced) && $can('sales.orders.cancel')">
    <form
                        method="POST"
                        ref="cancelOrderForm"
                        :action="$route('admin.sales.orders.cancel', $page.props.order?.id)"
                    >
                        <input type="hidden" name="_token" :value="$csrf()" />
    </form>

                    <Button
                        variant="transparent"
                        @click="$emitter.emit('open-confirm-modal', {
                            message: $t('admin::app.sales.orders.view.cancel-msg'),
                            agree: () => $refs.cancelOrderForm.submit(),
                        })"
                    >
                        <span class="icon-cancel text-2xl" aria-hidden="true"></span>
                        {{ $t('admin::app.sales.orders.view.cancel') }}
                    </Button>
                </template>

            </div>

            <template v-if="$truthy(($page.props.order?.has_customer_restricted_item))">
    <div class="mt-4 flex items-start gap-3 rounded-md border border-amber-300 bg-amber-50 p-3 text-sm text-amber-900 dark:border-amber-700 dark:bg-amber-900/20 dark:text-amber-200">
                    <span class="icon-information mt-0.5 text-lg"></span>

                    <div>
                        <p class="font-semibold">
                            {{ $t('admin::app.sales.orders.view.booking-cancellation-not-allowed.title') }}
    </p>

                        <p class="text-xs">
                            {{ $t('admin::app.sales.orders.view.booking-cancellation-not-allowed.description') }}
    </p>
                    </div>
                </div>
            </template>
        </div>
        </template>
        <template #default>
                    <div class="box-shadow rounded-sm bg-white dark:bg-gray-900">
                        <div class="flex justify-between p-4">
                            <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.sales.orders.view.order-items') }} ({{ $len($page.props.order?.items) }})
                            </p>

                            <p class="text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.sales.orders.view.grand-total', { 'grand_total': $core.formatBasePrice($page.props.order?.base_grand_total) }) }}
    </p>
                        </div>

                        <!-- Order items -->
                        <div class="grid">

                            <template v-for="(item, idx1) in $values($page.props.order?.items)" :key="idx1">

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
                                        <div class="grid place-content-start gap-1.5">
                                            <p
                                                class="break-all text-base font-semibold text-gray-800 dark:text-white"

                                            >
                                                {{ item?.name }}
                                            </p>

                                            <div class="flex flex-col place-items-start gap-1.5">
                                                <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.sales.orders.view.amount-per-unit', { 'amount': $core.formatBasePrice(item?.base_price), 'qty': item?.qty_ordered }) }}
    </p>

                                                <template v-if="(item?.additional?.['attributes'] !== undefined) && !(item?.additional?.['attributes'] == null)">
    <template v-for="(attribute, idx2) in $values(item?.additional?.['attributes'])" :key="idx2">
    <p
                                                            class="text-gray-600 dark:text-gray-300"

                                                        >
                                                            <template v-if="!((attribute?.['attribute_type'] !== undefined) && !(attribute?.['attribute_type'] == null)) || (attribute?.['attribute_type'] != 'file')">                                                            {{ attribute?.['attribute_name'] }} : {{ attribute?.['option_label'] }}
                                                            </template><template v-else>                                                            {{ attribute?.['attribute_name'] }} :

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
                                                    {{ $t('admin::app.sales.orders.view.sku', { 'sku': item?.ordered_item?.sku }) }}
    </p>

                                                <p class="text-gray-600 dark:text-gray-300">
                                                    {{ ($truthy(item?.qty_ordered) ? $t('admin::app.sales.orders.view.item-ordered', { 'qty_ordered': item?.qty_ordered }) : '') }}

                                                    {{ ($truthy(item?.qty_invoiced) ? $t('admin::app.sales.orders.view.item-invoice', { 'qty_invoiced': item?.qty_invoiced }) : '') }}

                                                    {{ ($truthy(item?.qty_shipped) ? $t('admin::app.sales.orders.view.item-shipped', { 'qty_shipped': item?.qty_shipped }) : '') }}

                                                    {{ ($truthy(item?.qty_refunded) ? $t('admin::app.sales.orders.view.item-refunded', { 'qty_refunded': item?.qty_refunded }) : '') }}

                                                    {{ ($truthy(item?.qty_canceled) ? $t('admin::app.sales.orders.view.item-canceled', { 'qty_canceled': item?.qty_canceled }) : '') }}
                                                </p>
                                            </div>
                                        </div>
                                    </div>

                                    <div class="grid place-content-start gap-1">
                                        <div class="">
                                            <p class="flex items-center justify-end gap-x-1 text-base font-semibold text-gray-800 dark:text-white">
                                                {{ $core.formatBasePrice((($number(item?.base_total) + $number(item?.base_tax_amount)) - $number(item?.base_discount_amount))) }}
                                            </p>
                                        </div>

                                        <div class="flex flex-col place-items-start items-end gap-1.5">
                                            <template v-if="$core.getConfigData('sales.taxes.sales.display_prices') == 'including_tax'">
    <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.sales.orders.view.price', { 'price': $core.formatBasePrice(item?.base_price_incl_tax) }) }}
    </p>
                                            </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_prices') == 'both'">
    <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.sales.orders.view.price-excl-tax', { 'price': $core.formatBasePrice(item?.base_price) }) }}
    </p>

                                                <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.sales.orders.view.price-incl-tax', { 'price': $core.formatBasePrice(item?.base_price_incl_tax) }) }}
    </p>
                                            </template><template v-else>
    <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.sales.orders.view.price', { 'price': $core.formatBasePrice(item?.base_price) }) }}
    </p>
                                            </template>
                                            <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.orders.view.tax', { 'percent': $cat($numberFormat(item?.tax_percent, 2), '%'), 'tax': $core.formatBasePrice(item?.base_tax_amount) }) }}
    </p>

                                            <template v-if="$page.props.order?.base_discount_amount > 0">
    <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.sales.orders.view.discount', { 'discount': $core.formatBasePrice(item?.base_discount_amount) }) }}
    </p>
                                            </template>
                                            <template v-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'including_tax'">
    <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.sales.orders.view.sub-total', { 'sub_total': $core.formatBasePrice(item?.base_total_incl_tax) }) }}
    </p>
                                            </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'both'">
    <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.sales.orders.view.sub-total-excl-tax', { 'sub_total': $core.formatBasePrice(item?.base_total) }) }}
    </p>

                                                <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.sales.orders.view.sub-total-incl-tax', { 'sub_total': $core.formatBasePrice(item?.base_total_incl_tax) }) }}
    </p>
                                            </template><template v-else>
    <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.sales.orders.view.sub-total', { 'sub_total': $core.formatBasePrice(item?.base_total) }) }}
    </p>
                                            </template>
    </div>
                                    </div>
                                </div>

                            </template>

                        </div>

                        <div class="mt-4 flex flex-auto justify-end p-4">
                            <div class="grid max-w-max gap-2 text-sm">

                                <!-- Sub Total -->
                                <template v-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'including_tax'">
    <div class="flex w-full justify-between gap-x-5">
                                        <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.orders.view.summary-sub-total-incl-tax') }}
    </p>

                                        <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                            {{ $core.formatBasePrice($page.props.order?.base_sub_total_incl_tax) }}
                                        </p>
                                    </div>
                                </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_subtotal') == 'both'">
    <div class="flex w-full justify-between gap-x-5">
                                        <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.orders.view.summary-sub-total-excl-tax') }}
    </p>

                                        <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                            {{ $core.formatBasePrice($page.props.order?.base_sub_total) }}
                                        </p>
                                    </div>

                                    <div class="flex w-full justify-between gap-x-5">
                                        <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.orders.view.summary-sub-total-incl-tax') }}
    </p>

                                        <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                            {{ $core.formatBasePrice($page.props.order?.base_sub_total_incl_tax) }}
                                        </p>
                                    </div>
                                </template><template v-else>
    <div class="flex w-full justify-between gap-x-5">
                                        <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.orders.view.summary-sub-total') }}
    </p>

                                        <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                            {{ $core.formatBasePrice($page.props.order?.base_sub_total) }}
                                        </p>
                                    </div>
                                </template>

                                <!-- Shipping And Handling -->
                                <template v-if="$truthy(($page.props.order?.have_stockable_items))">
    <template v-if="$core.getConfigData('sales.taxes.sales.display_shipping_amount') == 'including_tax'">
    <div class="flex w-full justify-between gap-x-5">
                                            <p class="leading-5! text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.orders.view.shipping-and-handling-incl-tax') }}
    </p>

                                            <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                                {{ $core.formatBasePrice($page.props.order?.base_shipping_amount_incl_tax) }}
                                            </p>
                                        </div>
                                    </template><template v-else-if="$core.getConfigData('sales.taxes.sales.display_shipping_amount') == 'both'">
    <div class="flex w-full justify-between gap-x-5">
                                            <p class="leading-5! text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.orders.view.shipping-and-handling-excl-tax') }}
    </p>

                                            <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                                {{ $core.formatBasePrice($page.props.order?.base_shipping_amount) }}
                                            </p>
                                        </div>

                                        <div class="flex w-full justify-between gap-x-5">
                                            <p class="leading-5! text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.orders.view.shipping-and-handling-incl-tax') }}
    </p>

                                            <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                                {{ $core.formatBasePrice($page.props.order?.base_shipping_amount_incl_tax) }}
                                            </p>
                                        </div>
                                    </template><template v-else>
    <div class="flex w-full justify-between gap-x-5">
                                            <p class="leading-5! text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.orders.view.shipping-and-handling') }}
    </p>

                                            <p class="font-semibold leading-5! text-gray-600 dark:text-gray-300">
                                                {{ $core.formatBasePrice($page.props.order?.base_shipping_amount) }}
                                            </p>
                                        </div>
                                    </template>
    </template>

                                <!-- Tax Amount -->
                                <div class="flex w-full justify-between gap-x-5">
                                    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.orders.view.summary-tax') }}
    </p>

                                    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $core.formatBasePrice($page.props.order?.base_tax_amount) }}
                                    </p>
                                </div>

                                <!-- Discount -->
                                <div class="flex w-full justify-between gap-x-5">
                                    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.orders.view.summary-discount') }}
    </p>

                                    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $core.formatBasePrice($page.props.order?.base_discount_amount) }}
                                    </p>
                                </div>

                                <!-- Grand Total -->
                                <div class="flex w-full justify-between gap-x-5">
                                    <p class="text-base font-semibold leading-5! text-gray-800 dark:text-white">
                                        {{ $t('admin::app.sales.orders.view.summary-grand-total') }}
    </p>

                                    <p class="text-base font-semibold leading-5! text-gray-800 dark:text-white">
                                        {{ $core.formatBasePrice($page.props.order?.base_grand_total) }}
                                    </p>
                                </div>

                                <!-- Total Paid -->
                                <div class="flex w-full justify-between gap-x-5">
                                    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.orders.view.total-paid') }}
    </p>

                                    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $core.formatBasePrice($page.props.order?.base_grand_total_invoiced) }}
                                    </p>
                                </div>

                                <!-- Total Refund -->
                                <div class="flex w-full justify-between gap-x-5">
                                    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.orders.view.total-refund') }}
    </p>

                                    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $core.formatBasePrice($page.props.order?.base_grand_total_refunded) }}
                                    </p>
                                </div>

                                <!-- Total Due -->
                                <div class="flex w-full justify-between gap-x-5 font-semibold">
                                    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.orders.view.total-due') }}
    </p>

                                    <template v-if="$page.props.order?.status != 'canceled'">
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                            {{ $core.formatBasePrice($page.props.order?.base_total_due) }}
                                        </p>
                                    </template><template v-else>
    <p class="leading-5! text-gray-600 dark:text-gray-300">
                                            {{ $core.formatBasePrice(0.0) }}
                                        </p>
                                    </template>
    </div>

                            </div>
                        </div>
                    </div>

                    <!-- Customer's comment form -->
                    <div class="box-shadow rounded-sm bg-white dark:bg-gray-900">
                        <p class="p-4 pb-0 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.sales.orders.view.comments') }}
    </p>

                        <AdminForm :action="$route('admin.sales.orders.comment', $page.props.order?.id)" v-slot="{ meta, errors, setValues, setFieldError }">
                            <div class="p-4">
                                <div class="mb-2.5">
                                    <FormField>
                                        <FormControl type="textarea" id="comment" name="comment" rules="required" :label="$t('admin::app.sales.orders.view.comments')" :placeholder="$t('admin::app.sales.orders.view.write-your-comment')" rows="3" />
                                        <FormError control-name="comment" />
    </FormField>
    </div>

                                <div class="flex items-center justify-between">
                                    <label
                                        class="flex w-max cursor-pointer select-none items-center gap-1 p-1.5"
                                        for="customer_notified"
                                    >
                                        <input
                                            type="checkbox"
                                            name="customer_notified"
                                            id="customer_notified"
                                            value="1"
                                            class="peer hidden"
                                        >

                                        <span
                                            class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl peer-checked:text-blue-600"
                                            role="button"
                                            tabindex="0"
                                        >
                                        </span>

                                        <p class="flex cursor-pointer items-center gap-x-1 font-semibold text-gray-600 hover:text-gray-800 dark:text-gray-300 dark:hover:text-gray-100">
                                            {{ $t('admin::app.sales.orders.view.notify-customer') }}
    </p>
                                    </label>

                                    <button
                                        type="submit"
                                        class="secondary-button"
                                        :aria-label="$t('admin::app.sales.orders.view.submit-comment')"
                                    >
                                        {{ $t('admin::app.sales.orders.view.submit-comment') }}
    </button>
                                </div>
                            </div>
                        </AdminForm>
                        <span class="block w-full border-b dark:border-gray-800"></span>

                        <!-- Comment List -->
                        <template v-for="(comment, idx1) in $values($page.props.order?.comments)" :key="idx1">
    <div class="grid gap-1.5 p-4">
                                <p
                                    class="break-all text-base leading-6 text-gray-800 dark:text-white"

                                >
                                    {{ comment?.comment }}
                                </p>

                                <!-- Notes List Title and Time -->
                                <p class="flex items-center gap-2 text-gray-600 dark:text-gray-300">
                                    <template v-if="$truthy(comment?.customer_notified)">
    <span class="icon-done h-fit rounded-full bg-blue-100 text-2xl text-blue-600"></span>

                                        <span v-html="$tHtml('admin::app.sales.orders.view.customer-notified', { 'date': $core.formatDate(comment?.created_at, 'Y-m-d H:i:s a') })"></span>
    </template><template v-else>
    <span class="icon-close h-fit rounded-full bg-red-100 text-2xl text-red-600"></span>

                                        <span v-html="$tHtml('admin::app.sales.orders.view.customer-not-notified', { 'date': $core.formatDate(comment?.created_at, 'Y-m-d H:i:s a') })"></span>
    </template>
    </p>
                            </div>

                            <span class="block w-full border-b dark:border-gray-800"></span>
                        </template>
    </div>

        </template>
        <template #side>
                    <!-- Customer and address information -->
                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.orders.view.customer') }}
    </p>
                        </template><template #content>
                            <div :class="($truthy($page.props.order?.billing_address) ? 'pb-4' : '')">
                                <div class="flex flex-col gap-1.5">
                                    <p
                                        class="font-semibold text-gray-800 dark:text-white"

                                    >
                                        {{ $page.props.order?.customer_full_name }}
                                    </p>

                                    <p
                                        class="text-gray-600 dark:text-gray-300"

                                    >
                                        {{ $page.props.order?.customer_email }}
                                    </p>

                                    <p
                                        class="text-gray-600 dark:text-gray-300"

                                    >
                                        {{ $t('admin::app.sales.orders.view.customer-group') }} : {{ ($truthy($page.props.order?.is_guest) ? $core.getGuestCustomerGroup()?.name : (((((((($page.props.order !== undefined) && !($page.props.order == null)) && ($page.props.order?.customer !== undefined)) && !($page.props.order?.customer == null)) && ($page.props.order?.customer?.group !== undefined)) && !($page.props.order?.customer?.group == null)) && ($page.props.order?.customer?.group?.name !== undefined)) && !($page.props.order?.customer?.group?.name == null) ? $page.props.order?.customer?.group?.name : '')) }}
                                    </p>

                                </div>
                            </div>

                            <!-- Billing Address -->
                            <template v-if="$truthy($page.props.order?.billing_address)">
    <span class="block w-full border-b dark:border-gray-800"></span>

                                <div :class="($truthy($page.props.order?.shipping_address) ? 'pb-4' : '')">

                                    <div class="flex items-center justify-between">
                                        <p class="py-4 text-base font-semibold text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.orders.view.billing-address') }}
    </p>
                                    </div>

                                    <IncludeSalesAddress :scope="{ address: ($page.props.order?.billing_address), hasCustomerRestrictedItem: ($page.props.order?.has_customer_restricted_item), haveStockableItems: ($page.props.order?.have_stockable_items) }" />

                                </div>
                            </template>
                            <!-- Shipping Address -->
                            <template v-if="$truthy($page.props.order?.shipping_address)">
    <span class="block w-full border-b dark:border-gray-800"></span>

                                <div class="flex items-center justify-between">
                                    <p class="py-4 text-base font-semibold text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.orders.view.shipping-address') }}
    </p>
                                </div>

                                <IncludeSalesAddress :scope="{ address: ($page.props.order?.shipping_address), hasCustomerRestrictedItem: ($page.props.order?.has_customer_restricted_item), haveStockableItems: ($page.props.order?.have_stockable_items) }" />

                            </template>
    </template>

                    </Accordion>
                    <!-- Order Information -->
                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.orders.view.order-information') }}
    </p>
                        </template><template #content>
                            <div class="flex w-full justify-start gap-5">
                                <div class="flex flex-col gap-y-1.5">
                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.orders.view.order-date') }}
    </p>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.orders.view.order-status') }}
    </p>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.orders.view.channel') }}
    </p>
                                </div>

                                <div class="flex flex-col gap-y-1.5">

                                    <!-- Order Date -->
                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ $core.formatDate($page.props.order?.created_at) }}
                                    </p>

                                    <!-- Order Status -->
                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ $page.props.order?.status_label }}
                                    </p>

                                    <!-- Order Channel -->
                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ $page.props.order?.channel_name }}
                                    </p>

                                </div>
                            </div>
                        </template>

                    </Accordion>
                    <!-- Payment and Shipping Information-->
                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.orders.view.payment-and-shipping') }}
    </p>
                        </template><template #content>
                            <div>
                                <!-- Payment method -->
                                <p class="font-semibold text-gray-800 dark:text-white">
                                    {{ $page.props.order?.payment_title }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.view.payment-method') }}
    </p>

                                <!-- Currency -->
                                <p
                                    class="pt-4 font-semibold text-gray-800 dark:text-white"

                                >
                                    {{ $page.props.order?.order_currency_code }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.view.currency') }}
    </p>

                                <!-- Additional details -->
                                <template v-if="!!$truthy(($page.props.order?.payment_additional_details))">
    <p
                                        class="pt-4 font-semibold text-gray-800 dark:text-white"

                                    >
                                        {{ ($page.props.order?.payment_additional_details)?.['title'] }}
                                    </p>

                                    <p
                                        class="text-gray-600 dark:text-gray-300"

                                    >
                                        {{ ($page.props.order?.payment_additional_details)?.['value'] }}
                                    </p>
                                </template>

                            </div>

                            <!-- Shipping Method and Price Details -->
                            <template v-if="$truthy($page.props.order?.shipping_address)">
    <span class="mt-4 block w-full border-b dark:border-gray-800"></span>

                                <div class="pt-4">
                                    <p
                                        class="font-semibold text-gray-800 dark:text-white"

                                    >
                                        {{ $page.props.order?.shipping_title }}
                                    </p>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.orders.view.shipping-method') }}
    </p>

                                    <p class="pt-4 font-semibold text-gray-800 dark:text-white">
                                        {{ $core.formatBasePrice(['including_tax', 'both'].includes($core.getConfigData('sales.taxes.sales.display_shipping_amount') as string) ? $page.props.order?.base_shipping_amount_incl_tax : $page.props.order?.base_shipping_amount) }}
                                    </p>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.orders.view.shipping-price') }}
    </p>
                                </div>

                            </template>
    </template>

                    </Accordion>
                    <!-- Sections packages add beside the payment information -->
                    <SectionOutlet mount="admin.order.details.payment" :sections="$page.props.sections" />
                    <!-- Invoice Information-->
                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.orders.view.invoices') }} ({{ $len($page.props.order?.invoices) }})
                            </p>
                        </template><template #content>
                            <template v-for="([index, invoice], idx1) in $entries($page.props.order?.invoices)" :key="idx1">
    <div class="grid gap-y-2.5">
                                    <div>
                                        <p class="font-semibold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.sales.orders.view.invoice-id', { 'invoice': ((((invoice !== undefined) && !(invoice == null)) && (invoice?.increment_id !== undefined)) && !(invoice?.increment_id == null) ? invoice?.increment_id : invoice?.id) }) }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $core.formatDate(invoice?.created_at, 'd M, Y H:i:s a') }}
                                        </p>
                                    </div>

                                    <div class="flex gap-2.5">
                                        <a
                                            :href="$route('admin.sales.invoices.view', invoice?.id)"
                                            class="text-sm text-blue-600 transition-all hover:underline"
                                        >
                                            {{ $t('admin::app.sales.orders.view.view') }}
    </a>

                                        <a
                                            :href="$route('admin.sales.invoices.print', invoice?.id)"
                                            class="text-sm text-blue-600 transition-all hover:underline"
                                        >
                                            {{ $t('admin::app.sales.orders.view.download-pdf') }}
    </a>
                                    </div>
                                </div>

                                <template v-if="index < ($len($page.props.order?.invoices) - 1)">
    <span class="mb-4 mt-4 block w-full border-b dark:border-gray-800"></span>
                                </template>
    </template><template v-if="!$len($entries($page.props.order?.invoices))">
    <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.view.no-invoice-found') }}
    </p>
                            </template>
    </template>

                    </Accordion>
                    <!-- Shipment Information-->
                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.orders.view.shipments') }} ({{ $len($page.props.order?.shipments) }})
                            </p>
                        </template><template #content>
                            <template v-for="(shipment, idx1) in $values($page.props.order?.shipments)" :key="idx1">
    <div class="grid gap-y-2.5">
                                    <div>
                                        <!-- Shipment Id -->
                                        <p class="font-semibold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.sales.orders.view.shipment', { 'shipment': shipment?.id }) }}
    </p>

                                        <!-- Shipment Created -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $core.formatDate(shipment?.created_at, 'd M, Y H:i:s a') }}
                                        </p>
                                    </div>

                                    <div class="flex gap-2.5">
                                        <a
                                            :href="$route('admin.sales.shipments.view', shipment?.id)"
                                            class="text-sm text-blue-600 transition-all hover:underline"
                                        >
                                            {{ $t('admin::app.sales.orders.view.view') }}
    </a>
                                    </div>
                                </div>
                            </template><template v-if="!$len($values($page.props.order?.shipments))">
    <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.view.no-shipment-found') }}
    </p>
                            </template>
    </template>

                    </Accordion>
                    <!-- Refund Information -->
                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.sales.orders.view.refund') }}
    </p>
                        </template><template #content>
                            <template v-for="(refund, idx1) in $values($page.props.order?.refunds)" :key="idx1">
    <div class="grid gap-y-2.5">
                                    <div>
                                        <p class="font-semibold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.sales.orders.view.refund-id', { 'refund': refund?.id }) }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $core.formatDate(refund?.created_at, 'd M, Y H:i:s a') }}
                                        </p>

                                        <p class="mt-4 font-semibold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.sales.orders.view.name') }}
    </p>

                                        <p
                                            class="text-gray-600 dark:text-gray-300"

                                        >
                                            {{ refund?.order?.customer_full_name }}
                                        </p>

                                        <p class="mt-4 font-semibold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.sales.orders.view.status') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.orders.view.refunded') }}
                                            <span class="font-semibold text-gray-800 dark:text-white">
                                                {{ $core.formatBasePrice(refund?.base_grand_total) }}
                                            </span>
                                        </p>
                                    </div>

                                    <div class="flex gap-2.5">
                                        <a
                                            :href="$route('admin.sales.refunds.view', refund?.id)"
                                            class="text-sm text-blue-600 transition-all hover:underline"
                                        >
                                            {{ $t('admin::app.sales.orders.view.view') }}
    </a>
                                    </div>
                                </div>
                            </template><template v-if="!$len($values($page.props.order?.refunds))">
    <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.view.no-refund-found') }}
    </p>
                            </template>
    </template>

                    </Accordion>

        </template>
    </DetailPage>
</template>
