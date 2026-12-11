<!-- `v-catalog-rule-create-form`, ported from resources/views/admin/marketing/promotions/catalog-rules/create.html -->
<script>
import { defineComponent } from 'vue'
import { $old } from '@admin/runtime'
import VCatalogRuleConditionItem from './VCatalogRuleConditionItem.vue'

export default defineComponent({
    name: 'VCatalogRuleCreateForm',
    components: { VCatalogRuleConditionItem },

    data() {
        return {
            conditionType: `${$old('condition_type', 1)}`,

            conditions: []
        }
    },

    methods: {
        addCondition() {
            this.conditions.push({
                'attribute': '',
                'operator': '==',
                'value': '',
            });
        },

        removeCondition(condition) {
            let index = this.conditions.indexOf(condition)

            this.conditions.splice(index, 1)
        },

        onSubmit(e) {
            this.$root.onSubmit(e)
        },

        redirectBack(fallbackUrl) {
            this.$root.redirectBack(fallbackUrl)
        }
    }
})
</script>

<template>
                <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                    <!-- Left sub-components -->
                    <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                        <!-- General Form -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.marketing.promotions.catalog-rules.create.general') }}
    </p>

                            <!-- Name -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.promotions.catalog-rules.create.name') }}
    </FormLabel>
                                <FormControl type="text" id="name" name="name" rules="required" :value="$old('name')" :label="$t('admin::app.marketing.promotions.catalog-rules.create.name')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.create.name')" />
                                <FormError control-name="name" />
    </FormField>
                            <!-- Description -->
                            <FormField class="mb-0!">
                                <FormLabel>
                                    {{ $t('admin::app.marketing.promotions.catalog-rules.create.description') }}
    </FormLabel>
                                <FormControl type="textarea" class="text-gray-600 dark:text-gray-300" id="description" name="description" :value="$old('description')" :label="$t('admin::app.marketing.promotions.catalog-rules.create.description')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.create.description')" />
                                <FormError control-name="description" />
    </FormField>
    </div>

                        <!-- Conditions -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <div class="flex items-center justify-between gap-4">
                                <p class="text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.catalog-rules.create.conditions') }}
    </p>

                                <!-- Condition Type -->
                                <FormField class="mb-0!">
                                    <FormControl type="select" class="text-gray-400 ltr:pr-10 rtl:pl-10 dark:border-gray-800" id="condition_type" name="condition_type" v-model="conditionType" :label="$t('admin::app.marketing.promotions.catalog-rules.condition-type')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.condition-type')">
                                        <option value="1">
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.create.all-conditions-true') }}
    </option>

                                        <option value="2">
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.create.any-conditions-true') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="condition_type" />
    </FormField>
    </div>

                            <v-catalog-rule-condition-item
                                v-for='(condition, index) in conditions'
                                :condition="condition"
                                :key="index"
                                :index="index"
                                @onRemoveCondition="removeCondition($event)"
                             />

                            <div
                                class="secondary-button mt-4 max-w-max"
                                @click="addCondition"
                            >
                                {{ $t('admin::app.marketing.promotions.catalog-rules.create.add-condition') }}
    </div>

                        </div>

                        <!-- Actions -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <div class="grid gap-1.5">
                                <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.catalog-rules.create.actions') }}
    </p>

                                <div class="flex gap-4 max-sm:flex-wrap">
                                    <!-- Action Type -->
                                    <FormField class="w-full">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.create.action-type') }}
    </FormLabel>
                                        <FormControl type="select" class="h-9.75" id="action_type" name="action_type" rules="required" :value="($old('action_type') ?? 'by_percent')" :label="$t('admin:create:app.promotions.catalog-rules.create.action-type')">
                                            <option
                                                value="by_percent"
                                                v-bind="$attrString(($old('action_type') == 'by_percent' ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.catalog-rules.create.percentage-product-price') }}
    </option>

                                            <option
                                                value="by_fixed"
                                                v-bind="$attrString(($old('action_type') == 'by_fixed' ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.catalog-rules.create.fixed-amount') }}
    </option>
                                        </FormControl>
                                        <FormError control-name="action_type" />
    </FormField>
                                    <!-- Discount Amount -->
                                    <FormField class="w-full">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.create.discount-amount') }}
    </FormLabel>
                                        <FormControl type="text" id="discount_amount" name="discount_amount" rules="required" :value="($old('discount_amount') ?? 0)" :label="$t('admin::app.marketing.promotions.catalog-rules.create.discount-amount')" />
                                        <FormError control-name="discount_amount" />
    </FormField>
                                    <!-- End Other Rules -->
                                    <FormField class="w-full">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.create.end-other-rules') }}
    </FormLabel>
                                        <FormControl type="select" class="h-9.75" id="end_other_rules" name="end_other_rules" :value="($old('end_other_rules') ?? 0)" :label="$t('admin::app.marketing.promotions.catalog-rules.create.end-other-rules')">
                                            <option
                                                value="0"
                                                v-bind="$attrString((!$truthy($old('end_other_rules')) ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.catalog-rules.create.no') }}
    </option>

                                            <option
                                                value="1"
                                                v-bind="$attrString(($truthy($old('end_other_rules')) ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.catalog-rules.create.yes') }}
    </option>
                                        </FormControl>
                                        <FormError control-name="end_other_rules" />
    </FormField>
    </div>
                            </div>
                        </div>

                    </div>

                    <!-- Right sub-components -->
                    <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">

                        <!-- Settings -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.catalog-rules.create.settings') }}
    </p>
                            </template><template #content>
                                <!-- Sort Order -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.catalog-rules.create.priority') }}
    </FormLabel>
                                    <FormControl type="text" id="sort_order" name="sort_order" :value="$old('sort_order')" :label="$t('admin::app.marketing.promotions.catalog-rules.create.priority')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.create.priority')" />
                                    <FormError control-name="sort_order" />
    </FormField>
                                <!-- Channels -->
                                <div class="mb-4">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.catalog-rules.create.channels') }}
    </FormLabel>
                                    <template v-for="(channel, idx1) in $values($core.getAllChannels())" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                            <FormControl type="checkbox" :id="$cat('channel_', '_', channel?.id)" name="channels[]" rules="required" :value="channel?.id" :for="$cat('channel_', '_', channel?.id)" :label="$t('admin::app.marketing.promotions.catalog-rules.create.channels')" :checked="$in(channel?.id, $old('channels[]', []))" />
                                            <label
                                                class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                                :for="$cat('channel_', '_', channel?.id)"

                                            >
                                                {{ $core.getChannelName(channel) }}
                                            </label>
                                        </FormField>
    </template>
                                    <FormError control-name="channels[]" />
    </div>

                                <!-- Customer Groups -->
                                <div class="mb-4">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.catalog-rules.create.customer-groups') }}
    </FormLabel>
                                    <template v-for="(customerGroup, idx1) in $iter($page.props.customerGroups)" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                            <FormControl type="checkbox" :id="$cat('customer_group_', '_', customerGroup?.id)" name="customer_groups[]" rules="required" :value="customerGroup?.id" :for="$cat('customer_group_', '_', customerGroup?.id)" :label="$t('admin::app.marketing.promotions.catalog-rules.create.customer-groups')" :checked="$in(customerGroup?.id, $old('customer_groups[]', []))" />
                                            <label
                                                class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                                :for="$cat('customer_group_', '_', customerGroup?.id)"

                                            >
                                                {{ customerGroup?.name }}
                                            </label>
                                        </FormField>
    </template>
                                    <FormError control-name="customer_groups[]" />
    </div>

                                <!-- Status -->
                                <FormField class="mb-0!">
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.catalog-rules.create.status') }}
    </FormLabel>
                                    <FormControl type="switch" name="status" value="1" :label="$t('admin::app.marketing.promotions.catalog-rules.create.status')" />
                                    <FormError control-name="status" />
    </FormField>
    </template>

                        </Accordion>

                        <!-- Marketing Time-->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.catalog-rules.create.marketing-time') }}
    </p>
                            </template><template #content>
                                <div class="flex gap-4">
                                    <!-- Starts From -->
                                    <FormField class="mb-0!">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.create.from') }}
    </FormLabel>
                                        <FormControl type="date" id="starts_from" name="starts_from" :value="$old('starts_from')" :label="$t('admin::app.marketing.promotions.catalog-rules.create.from')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.create.from')" />
                                        <FormError control-name="starts_from" />
    </FormField>
                                    <!-- Ends Till -->
                                    <FormField class="mb-0!">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.create.to') }}
    </FormLabel>
                                        <FormControl type="date" id="ends_till" name="ends_till" :value="$old('ends_till')" :label="$t('admin::app.marketing.promotions.catalog-rules.create.to')" :placeholder="$t('admin::app.marketing.promotions.catalog-rules.create.to')" />
                                        <FormError control-name="ends_till" />
    </FormField>
    </div>
                            </template>

                        </Accordion>

                    </div>
                </div>
</template>
