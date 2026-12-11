<!-- `v-create-refund`, ported from resources/views/admin/sales/refunds/create.html -->
<script>
import { defineComponent } from 'vue'
import { $number, $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCreateRefund',
    data() {
        return {
            refund: {
                items: Object.fromEntries(($props().order?.items ?? []).map(item => [item.id, item.qty_to_refund])),

                shipping: `${(($number($props().order?.base_shipping_invoiced) - $number($props().order?.base_shipping_refunded)) - $number($props().order?.base_shipping_discount_amount))}`,

                adjustment_refund: 0,

                adjustment_fee: 0,
            },

            totals: null,
        };
    },

    mounted() {

        this.updateTotals();
    },

    methods: {
        updateTotals() {
            var self = this;

            this.$axios.post(`${$route('admin.sales.refunds.update_totals', $props().order?.id)}`, this.refund)
                .then((response) => {
                    this.totals = response.data;
                })
                .catch((error) => {
                    self.$emitter.emit('add-flash', { type: 'warning', message: error.response.data.message });
                })
        }
    },
})
</script>

<template>
            <div>
                <div
                    class="transparent-button px-1 py-1.5 hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    @click="$refs.refund.open()"
                >
                    <span
                        class="icon-cancel text-2xl"
                        role="presentation"
                        tabindex="0"
                    >
                    </span>

                    {{ $t('admin::app.sales.orders.view.refund') }}
    </div>

                <!-- refund Create Drawer -->
                <AdminForm method="POST" :action="$route('admin.sales.refunds.store', $page.props.order?.id)" ref="refundForm" v-slot="{ meta, errors, setValues, setFieldError }">
                    <Drawer ref="refund" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #header>
                            <div class="grid h-8 gap-3">
                                <div class="flex items-center justify-between">
                                    <p class="text-xl font-medium dark:text-white">
                                        {{ $t('admin::app.sales.refunds.create.title') }}
    </p>

                                    <div class="flex gap-x-2.5">
                                        <!-- Update Quantity Button -->

                                        <template v-if="$can('sales.refunds.create')">
    <div
                                                class="transparent-button hover:bg-gray-200 dark:hover:bg-gray-800"
                                                @click="updateTotals"
                                            >
                                                {{ $t('admin::app.sales.refunds.create.update-totals-btn') }}
    </div>

    										<template v-for="(item, idx1) in $values($page.props.order?.items)" :key="idx1">
                                                <template v-if="!$truthy((item?.can_refund_after_rma))">
    </template>
    </template>
                                            <!-- Refund Submit Button -->
                                            <button
                                                type="submit"
                                                class="primary-button ltr:mr-11 rtl:ml-11"
                                                 :disabled="($truthy($page.props.canRefundAfterRMA) ? true : undefined)"                                         >
                                                {{ $t('admin::app.sales.refunds.create.refund-btn') }}
    </button>
                                        </template>
    </div>
                                </div>
                            </div>
                        </template><template #content>
                            <div class="grid p-4 pt-0!">
                                <div class="grid">
                                    <!-- Item Listing -->
                                    <template v-for="(item, idx1) in $values($page.props.order?.items)" :key="idx1">
    <template v-if="$truthy(item?.qty_to_refund)">
    <div class="flex justify-between gap-2.5 py-4">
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
                                                        <!-- Item Additional Attributes -->
                                                        <p
                                                            class="break-all text-base font-semibold text-gray-800 dark:text-white"

                                                        >
                                                            {{ item?.name }}
                                                        </p>

                                                        <div class="flex flex-col place-items-start gap-1.5">
                                                            <p class="text-gray-600 dark:text-gray-300">
                                                                {{ $t('admin::app.sales.refunds.create.amount-per-unit', { 'amount': $core.formatBasePrice(item?.base_price), 'qty': item?.qty_ordered }) }}
    </p>

                                                            <!-- Item Additional Attributes -->
                                                            <template v-if="(item?.additional?.['attributes'] !== undefined) && !(item?.additional?.['attributes'] == null)">
    <template v-for="(attribute, idx2) in $values(item?.additional?.['attributes'])" :key="idx2">
    <p
                                                                        class="text-gray-600 dark:text-gray-300"

                                                                    >
                                                                        <template v-if="!((attribute?.['attribute_type'] !== undefined) && !(attribute?.['attribute_type'] == null)) || (attribute?.['attribute_type'] != 'file')">                                                                        {{ attribute?.['attribute_name'] }} : {{ attribute?.['option_label'] }}
                                                                        </template><template v-else>                                                                        {{ attribute?.['attribute_name'] }} :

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
                                                            <!-- Item SKU -->
                                                            <p class="text-gray-600 dark:text-gray-300">
                                                                {{ $t('admin::app.sales.refunds.create.sku', { 'sku': item?.ordered_item?.sku }) }}
    </p>

                                                            <!-- Item Status -->
                                                            <p class="text-gray-600 dark:text-gray-300">
                                                                {{ ($truthy(item?.qty_ordered) ? $t('admin::app.sales.refunds.create.item-ordered', { 'qty_ordered': item?.qty_ordered }) : '') }}

                                                                {{ ($truthy(item?.qty_invoiced) ? $t('admin::app.sales.refunds.create.item-invoice', { 'qty_invoiced': item?.qty_invoiced }) : '') }}

                                                                {{ ($truthy(item?.qty_shipped) ? $t('admin::app.sales.refunds.create.item-shipped', { 'qty_shipped': item?.qty_shipped }) : '') }}

                                                                {{ ($truthy(item?.qty_refunded) ? $t('admin::app.sales.refunds.create.item-refunded', { 'qty_refunded': item?.qty_refunded }) : '') }}

                                                                {{ ($truthy(item?.qty_canceled) ? $t('admin::app.sales.refunds.create.item-canceled', { 'qty_canceled': item?.qty_canceled }) : '') }}
                                                            </p>
                                                        </div>
                                                    </div>
                                                </div>
                                            </div>

                                            <div class="justify-between gap-2.5 border-b border-slate-300 pb-4 dark:border-gray-800">
                                                <!-- Information -->
                                                <div class="flex justify-between">
                                                    <!-- Quantity to Refund -->
                                                    <div>
                                                        <FormLabel class="required">
                                                            {{ $t('admin::app.sales.refunds.create.qty-to-refund') }}
    </FormLabel>
                                                        <FormField class="mb-0!">
                                                            <FormControl type="text" :id="$cat('refund[items][', item?.id, ']')" :name="$cat('refund[items][', item?.id, ']')" :rules="$cat('required|numeric|min_value:0|max_value:', item?.qty_ordered)" v-model="refund.items[item.id]" :label="$t('admin::app.sales.refunds.create.qty-to-refund')" />
                                                            <FormError :control-name="$cat('refund[items][', item?.id, ']')" />
    </FormField>
    </div>

                                                    <!-- Item Order Summary -->
                                                    <div class="item flex w-full justify-end gap-5">
                                                        <div class="flex flex-col gap-y-1.5">
                                                            <p class="text-gray-600 dark:text-gray-300">
                                                                {{ $t('admin::app.sales.refunds.create.price') }}
    </p>

                                                            <p class="text-gray-600 dark:text-gray-300">
                                                                {{ $t('admin::app.sales.refunds.create.subtotal') }}
    </p>

                                                            <p class="text-gray-600 dark:text-gray-300">
                                                                {{ $t('admin::app.sales.refunds.create.tax-amount') }}
    </p>

                                                            <template v-if="$page.props.order?.base_discount_amount > 0">
    <p class="text-gray-600 dark:text-gray-300">
                                                                    {{ $t('admin::app.sales.refunds.create.discount-amount') }}
    </p>
                                                            </template>
                                                            <p class="font-semibold text-gray-600 dark:text-gray-300">
                                                                {{ $t('admin::app.sales.refunds.create.grand-total') }}
    </p>
                                                        </div>

                                                        <div class="flex flex-col gap-y-1.5">
                                                            <p class="text-gray-600 dark:text-gray-300">
                                                                {{ $core.formatBasePrice(item?.base_price) }}
                                                            </p>

                                                            <p class="text-gray-600 dark:text-gray-300">
                                                                {{ $core.formatBasePrice(item?.base_total) }}
                                                            </p>

                                                            <p class="text-gray-600 dark:text-gray-300">
                                                                {{ $core.formatBasePrice(item?.base_tax_amount) }}
                                                            </p>

                                                            <template v-if="$page.props.order?.base_discount_amount > 0">
    <p class="text-gray-600 dark:text-gray-300">
                                                                    {{ $core.formatBasePrice(item?.base_discount_amount) }}
                                                                </p>
                                                            </template>
                                                            <p class="font-semibold text-gray-600 dark:text-gray-300">
                                                                {{ $core.formatBasePrice((($number(item?.base_total) + $number(item?.base_tax_amount)) - $number(item?.base_discount_amount))) }}
                                                            </p>
                                                        </div>
                                                    </div>
                                                </div>
                                            </div>
                                        </template>
    </template>
    </div>

                                <div
                                    v-if="totals"
                                    class="mt-2.5 grid grid-cols-3 gap-x-5"
                                >
                                    <!-- Refund Shipping -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.sales.refunds.create.refund-shipping') }}
    </FormLabel>
                                        <FormControl type="text" id="refund[shipping]" name="refund[shipping]" v-model="refund.shipping" :rules="$cat('required|min_value:0|max_value:', $str(($number($page.props.order?.base_shipping_invoiced) - $number($page.props.order?.base_shipping_refunded))))" :label="$t('admin::app.sales.refunds.create.refund-shipping')" />
                                        <FormError control-name="refund[shipping]" />
    </FormField>
                                    <!-- Adjustment Refund -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.sales.refunds.create.adjustment-refund') }}
    </FormLabel>
                                        <FormControl type="text" id="refund[adjustment_refund]" name="refund[adjustment_refund]" v-model="refund.adjustment_refund" rules="required|min_value:0" :label="$t('admin::app.sales.refunds.create.adjustment-refund')" />
                                        <FormError control-name="refund[adjustment_refund]" />
    </FormField>
                                    <!-- Adjustment Fee -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.sales.refunds.create.adjustment-fee') }}
    </FormLabel>
                                        <FormControl type="text" id="refund[adjustment_fee]" name="refund[adjustment_fee]" v-model="refund.adjustment_fee" rules="required|min_value:0" :label="$t('admin::app.sales.refunds.create.adjustment-fee')" />
                                        <FormError control-name="refund[adjustment_fee]" />
    </FormField>
    </div>

                                <!-- Order Summary -->
                                <div class="flex w-full justify-end gap-5">
                                    <div class="flex flex-col gap-y-1.5">
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.refunds.create.subtotal') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.refunds.create.discount-amount') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.refunds.create.tax-amount') }}
    </p>

                                        <p class="font-semibold text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.refunds.create.grand-total') }}
    </p>
                                    </div>

                                    <div class="flex flex-col gap-y-1.5">
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ totals.subtotal.formatted_price }}
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ totals.discount.formatted_price }}
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ totals.tax.formatted_price }}
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ totals.grand_total.formatted_price }}
                                        </p>
                                    </div>
                                </div>
                            </div>
                        </template>
                        <!-- Drawer Header -->

                        <!-- Drawer Content -->

                    </Drawer>
    </AdminForm>
    </div>
</template>
