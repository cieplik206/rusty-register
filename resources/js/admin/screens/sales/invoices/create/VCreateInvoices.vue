<!-- `v-create-invoices`, ported from resources/views/admin/sales/invoices/create.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VCreateInvoices',

})
</script>

<template>
            <div>
                <div
                    class="transparent-button px-1 py-1.5 hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                        @click="$refs.invoice.open()"
                    >
                        <span
                            class="icon-sales text-2xl"
                            role="presentation"
                            tabindex="0"
                        ></span>

                        {{ $t('admin::app.sales.invoices.create.invoice') }}
    </div>

                <!-- Invoice Create drawer -->
                <AdminForm method="POST" :action="$route('admin.sales.invoices.store', $page.props.order?.id)" v-slot="{ meta, errors, setValues, setFieldError }">
                    <Drawer ref="invoice" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #header>
                            <div class="grid h-8 gap-3">
                                <div class="flex items-center justify-between">
                                    <p class="text-xl font-medium dark:text-white">
                                        {{ $t('admin::app.sales.invoices.create.new-invoice') }}
    </p>

                                    <template v-if="$can('sales.invoices.create')">
    <button
                                            type="submit"
                                            class="primary-button ltr:mr-11 rtl:ml-11"
                                        >
                                            {{ $t('admin::app.sales.invoices.create.create-invoice') }}
    </button>
                                    </template>
    </div>
                            </div>
                        </template><template #content>
                            <div class="grid p-4 pt-0!">
                                <template v-for="(item, idx1) in $values($page.props.order?.items)" :key="idx1">
    <template v-if="$truthy(item?.qty_to_invoice)">
    <div class="flex justify-between gap-2.5 border-b border-slate-300 py-4 dark:border-gray-800">
                                            <div class="flex gap-2.5">
                                                <template v-if="$truthy(item?.product?.base_image_url)">
    <img
                                                        class="relative h-15 max-h-15 w-full max-w-15 rounded-sm"
                                                        :src="item?.product?.base_image_url"
                                                    />
                                                </template><template v-else>
    <div class="relative h-15 max-h-15 w-full max-w-15 rounded-sm border border-dashed border-gray-300 dark:border-gray-800 dark:mix-blend-exclusion dark:invert">
                                                        <img :src="$asset('images/product-placeholders/front.svg')">

                                                        <p class="absolute bottom-1.5 w-full text-center text-[6px] font-semibold text-gray-400">
                                                            {{ $t('admin::app.sales.invoices.create.product-image') }}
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
                                                            {{ $t('admin::app.sales.invoices.create.amount-per-unit', { 'amount': $core.formatBasePrice(item?.base_price), 'qty': item?.qty_ordered }) }}
    </p>

                                                        <template v-if="(item?.additional?.['attributes'] !== undefined) && !(item?.additional?.['attributes'] == null)">
    <template v-for="(attribute, idx2) in $values(item?.additional?.['attributes'])" :key="idx2">
    <p
                                                                    class="text-gray-600 dark:text-gray-300"

                                                                >
                                                                    <template v-if="!((attribute?.['attribute_type'] !== undefined) && !(attribute?.['attribute_type'] == null)) || (attribute?.['attribute_type'] != 'file')">                                                                    {{ attribute?.['attribute_name'] }} : {{ attribute?.['option_label'] }}
                                                                    </template><template v-else>                                                                    {{ attribute?.['attribute_name'] }} :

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
                                                            {{ $t('admin::app.sales.invoices.create.sku', { 'sku': item?.sku }) }}
    </p>
                                                    </div>
                                                </div>
                                            </div>

                                            <div class="grid ltr:text-right rtl:text-left">
                                                <!-- Quantity Details -->
                                                <FormField>
                                                    <FormLabel class="required block!">
                                                        {{ $t('admin::app.sales.invoices.create.qty-to-invoiced') }}
    </FormLabel>
                                                    <FormControl type="text" class="w-25!" :id="$cat('invoice[items][', item?.id, ']')" :name="$cat('invoice[items][', item?.id, ']')" rules="required|numeric|min:0" :value="item?.qty_to_invoice" :label="$t('admin::app.sales.invoices.create.qty-to-invoiced')" :placeholder="$t('admin::app.sales.invoices.create.qty-to-invoiced')" />
                                                    <FormError :control-name="$cat('invoice[items][', item?.id, ']')" />
    </FormField>
    </div>
                                        </div>
                                    </template>
    </template>
                                <!-- Create Transaction Button -->
                                <FormField class="mb-0! flex w-max cursor-pointer select-none items-center gap-2.5 p-1.5">
                                    <FormControl type="checkbox" name="can_create_transaction" id="can_create_transaction" value="1" for="can_create_transaction" />
                                    <label
                                        for="can_create_transaction"
                                        class="cursor-pointer text-sm! font-semibold! text-gray-600! dark:text-gray-300!"
                                    >
                                        {{ $t('admin::app.sales.invoices.create.create-transaction') }}
    </label>
                                </FormField>
    </div>
                        </template>
                        <!-- Drawer Header -->

                        <!-- Drawer Content -->

                    </Drawer>
    </AdminForm>
    </div>
</template>
