<!-- `v-create-shipment`, ported from resources/views/admin/sales/shipments/create.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VCreateShipment',
    data() {
        return {
            source: "",
        };
    },

    methods: {
        onSourceChange() {
            this.setOriginalQuantityToAllShipmentInputElements();
        },

        getAllShipmentInputElements() {
            let allRefs = this.$refs;

            let allInputElements = [];

            Object.keys(allRefs).forEach((key) => {
                if (key.startsWith('shipment')) {
                    allInputElements.push(allRefs[key]);
                }
            });

            return allInputElements;
        },

        setOriginalQuantityToAllShipmentInputElements() {
            this.getAllShipmentInputElements().forEach((element) => {
                let data = Object.assign({}, element.dataset);

                element.value = data.originalQuantity;
            });
        }
    },
})
</script>

<template>
            <div>
                <div
                    class="transparent-button px-1 py-1.5 hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    @click="$refs.shipment.open()"
                >
                    <span
                        class="icon-ship text-2xl"
                        role="button"
                        tabindex="0"
                    >
                    </span>

                    {{ $t('admin::app.sales.orders.view.ship') }}
    </div>

                <!-- Shipment Create Drawer -->
                <AdminForm method="POST" :action="$route('admin.sales.shipments.store', $page.props.order?.id)" v-slot="{ meta, errors, setValues, setFieldError }">
                    <Drawer ref="shipment" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #header>
                            <div class="grid gap-3 sm:h-8">
                                <div class="flex items-center justify-between">
                                    <p class="text-xl font-medium dark:text-white">
                                        {{ $t('admin::app.sales.shipments.create.title') }}
    </p>

                                    <template v-if="$can('sales.shipments.create')">
    <button
                                            type="submit"
                                            class="primary-button ltr:mr-11 rtl:ml-11"
                                        >
                                            {{ $t('admin::app.sales.shipments.create.create-btn') }}
    </button>
                                    </template>
    </div>
                            </div>
                        </template><template #content>
                            <div class="grid p-4 pt-2">
                                <div class="grid grid-cols-2 gap-x-5">
                                    <!-- Carrier Name -->
                                    <FormField>
                                        <FormLabel>
                                            {{ $t('admin::app.sales.shipments.create.carrier-name') }}
    </FormLabel>
                                        <FormControl type="text" id="shipment[carrier_title]" name="shipment[carrier_title]" :label="$t('admin::app.sales.shipments.create.carrier-name')" :placeholder="$t('admin::app.sales.shipments.create.carrier-name')" />
                                        <FormError control-name="carrier_name" />
    </FormField>
                                    <!-- Tracking Number -->
                                    <FormField>
                                        <FormLabel>
                                            {{ $t('admin::app.sales.shipments.create.tracking-number') }}
    </FormLabel>
                                        <FormControl type="text" id="shipment[track_number]" name="shipment[track_number]" :label="$t('admin::app.sales.shipments.create.tracking-number')" :placeholder="$t('admin::app.sales.shipments.create.tracking-number')" />
                                        <FormError control-name="shipment[track_number]" />
    </FormField>
    </div>

                                <!-- Resource -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.sales.shipments.create.source') }}
    </FormLabel>
                                    <FormControl type="select" id="shipment[source]" name="shipment[source]" rules="required" v-model="source" :label="$t('admin::app.sales.shipments.create.source')" :placeholder="$t('admin::app.sales.shipments.create.source')" @change="onSourceChange">
                                        <template v-for="(inventorySource, idx1) in $values($page.props.order?.channel?.inventory_sources)" :key="idx1">
    <option
                                                :value="inventorySource?.id"

                                            >
                                                {{ inventorySource?.name }}
                                            </option>
                                        </template>
    </FormControl>
                                    <FormError control-name="shipment[source]" />
    </FormField>
                                <div class="grid">
                                    <!-- Item Listing -->
                                    <template v-for="(item, idx1) in $values($page.props.order?.items)" :key="idx1">
    <template v-if="(item?.qty_to_ship > 0) && $truthy(item?.product)">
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
                                                        <!-- Item Name -->
                                                        <p
                                                            class="text-base font-semibold text-gray-800 dark:text-white"

                                                        >
                                                            {{ item?.name }}
                                                        </p>

                                                        <div class="flex flex-col place-items-start gap-1.5">
                                                            <p class="text-gray-600 dark:text-gray-300">
                                                                {{ $t('admin::app.sales.shipments.create.amount-per-unit', { 'amount': $core.formatBasePrice(item?.base_price), 'qty': item?.qty_ordered }) }}
    </p>

                                                            <!--Additional Attributes -->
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
                                                                {{ $t('admin::app.sales.shipments.create.sku', { 'sku': item?.sku }) }}
    </p>

                                                            <!--Item Status -->
                                                            <p class="text-gray-600 dark:text-gray-300">
                                                                {{ ($truthy(item?.qty_ordered) ? $t('admin::app.sales.shipments.create.item-ordered', { 'qty_ordered': item?.qty_ordered }) : '') }}

                                                                {{ ($truthy(item?.qty_invoiced) ? $t('admin::app.sales.shipments.create.item-invoice', { 'qty_invoiced': item?.qty_invoiced }) : '') }}

                                                                {{ ($truthy(item?.qty_shipped) ? $t('admin::app.sales.shipments.create.item-shipped', { 'qty_shipped': item?.qty_shipped }) : '') }}

                                                                {{ ($truthy(item?.qty_refunded) ? $t('admin::app.sales.shipments.create.item-refunded', { 'qty_refunded': item?.qty_refunded }) : '') }}

                                                                {{ ($truthy(item?.qty_canceled) ? $t('admin::app.sales.shipments.create.item-canceled', { 'qty_canceled': item?.qty_canceled }) : '') }}
                                                            </p>
                                                        </div>
                                                    </div>
                                                </div>
                                            </div>

                                            <!-- Information -->
                                            <template v-for="(inventorySource, idx2) in $values($page.props.order?.channel?.inventory_sources)" :key="idx2">
    <div class="grid grid-cols-2 gap-2.5 border-b border-slate-300 py-2.5 dark:border-gray-800">
                                                    <div class="grid gap-1">
                                                        <!--Inventory Source -->
                                                        <p
                                                            class="text-base font-semibold text-gray-800 dark:text-white"

                                                        >
                                                            {{ inventorySource?.name }}
                                                        </p>

                                                        <!-- Available Quantity -->
                                                        <p class="text-gray-600 dark:text-gray-300">
                                                            {{ $t('admin::app.sales.shipments.create.qty-available') }} :

                                                            {{ (((item?.ordered_item?.product)?.type == 'bundle' ? item?.qty_ordered : $or((item?.ordered_item?.product)?.inventory_source_qtys?.[$str(inventorySource?.id)], 0))) }}
                                                        </p>
                                                    </div>

                                                    <div class="grid ltr:text-right rtl:text-left">

                                                        <!-- Quantity To Ship -->
                                                        <FormField class="mb-0!">
                                                            <FormLabel class="required block!">
                                                                {{ $t('admin::app.sales.shipments.create.qty-to-ship') }}
    </FormLabel>
                                                            <FormControl type="text" class="w-25!" :id="($cat('shipment[items][', item?.id, '][', inventorySource?.id, ']'))" :name="($cat('shipment[items][', item?.id, '][', inventorySource?.id, ']'))" :rules="$cat('required|numeric|min_value:0|max_value:', (item?.rma_remaining_qty)?.['qty'])" :value="(item?.rma_remaining_qty)?.['qty']" :label="$t('admin::app.sales.shipments.create.qty-to-ship')" :data-original-quantity="(item?.rma_remaining_qty)?.['qty']" :disabled="!$truthy((((item?.ordered_item?.product)?.type == 'bundle' ? item?.qty_ordered : $or((item?.ordered_item?.product)?.inventory_source_qtys?.[$str(inventorySource?.id)], 0)))) || source != inventorySource?.id" :ref="($cat('shipment[items][', item?.id, '][', inventorySource?.id, ']'))" />
                                                            <FormError :control-name="($cat('shipment[items][', item?.id, '][', inventorySource?.id, ']'))" />
    </FormField>
    </div>

    												<template v-if="$truthy((item?.rma_remaining_qty)?.['message'])">
    <p class="mt-1 text-xs italic text-green-600">{{ (item?.rma_remaining_qty)?.['message'] }}</p>
    												</template>
    </div>
                                            </template>
    </template>
    </template>
    </div>
                            </div>
                        </template>
                        <!-- Drawer Header -->

                        <!-- Drawer Content -->

                    </Drawer>
    </AdminForm>
    </div>
</template>
