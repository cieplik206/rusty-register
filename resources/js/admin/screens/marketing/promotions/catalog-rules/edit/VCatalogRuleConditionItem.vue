<!-- `v-catalog-rule-condition-item`, ported from resources/views/admin/marketing/promotions/catalog-rules/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $t } from '@admin/runtime'

export default defineComponent({
    name: 'VCatalogRuleConditionItem',
    props: ['index', 'condition'],

    data() {
        return {
            conditionAttributes: ($props().conditionAttributes),

            attributeTypeIndexes: {
                'product': 0
            },

            conditionOperators: {
                'price': [{
                        'operator': '==',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-equal-to')}`
                    }, {
                        'operator': '!=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-not-equal-to')}`
                    }, {
                        'operator': '>=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.equals-or-greater-than')}`
                    }, {
                        'operator': '<=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.equals-or-less-than')}`
                    }, {
                        'operator': '>',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.greater-than')}`
                    }, {
                        'operator': '<',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.less-than')}`
                    }],
                'decimal': [{
                        'operator': '==',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-equal-to')}`
                    }, {
                        'operator': '!=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-not-equal-to')}`
                    }, {
                        'operator': '>=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.equals-or-greater-than')}`
                    }, {
                        'operator': '<=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.equals-or-less-than')}`
                    }, {
                        'operator': '>',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.greater-than')}`
                    }, {
                        'operator': '<',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.less-than')}`
                    }],
                'integer': [{
                        'operator': '==',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-equal-to')}`
                    }, {
                        'operator': '!=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-not-equal-to')}`
                    }, {
                        'operator': '>=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.equals-or-greater-than')}`
                    }, {
                        'operator': '<=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.equals-or-less-than')}`
                    }, {
                        'operator': '>',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.greater-than')}`
                    }, {
                        'operator': '<',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.less-than')}`
                    }],
                'text': [{
                        'operator': '==',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-equal-to')}`
                    }, {
                        'operator': '!=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-not-equal-to')}`
                    }, {
                        'operator': '{}',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.contain')}`
                    }, {
                        'operator': '!{}',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.does-not-contain')}`
                    }],
                'boolean': [{
                        'operator': '==',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-equal-to')}`
                    }, {
                        'operator': '!=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-not-equal-to')}`
                    }],
                'date': [{
                        'operator': '==',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-equal-to')}`
                    }, {
                        'operator': '!=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-not-equal-to')}`
                    }, {
                        'operator': '>=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.equals-or-greater-than')}`
                    }, {
                        'operator': '<=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.equals-or-less-than')}`
                    }, {
                        'operator': '>',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.greater-than')}`
                    }, {
                        'operator': '<',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.less-than')}`
                    }],
                'datetime': [{
                        'operator': '==',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-equal-to')}`
                    }, {
                        'operator': '!=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-not-equal-to')}`
                    }, {
                        'operator': '>=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.equals-or-greater-than')}`
                    }, {
                        'operator': '<=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.equals-or-less-than')}`
                    }, {
                        'operator': '>',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.greater-than')}`
                    }, {
                        'operator': '<',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.less-than')}`
                    }],
                'select': [{
                        'operator': '==',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-equal-to')}`
                    }, {
                        'operator': '!=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-not-equal-to')}`
                    }],
                'radio': [{
                        'operator': '==',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-equal-to')}`
                    }, {
                        'operator': '!=',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.is-not-equal-to')}`
                    }],
                'multiselect': [{
                        'operator': '{}',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.contains')}`
                    }, {
                        'operator': '!{}',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.does-not-contain')}`
                    }],
                'checkbox': [{
                        'operator': '{}',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.contains')}`
                    }, {
                        'operator': '!{}',
                        'label': `${$t('admin::app.marketing.promotions.catalog-rules.edit.does-not-contain')}`
                    }]
            }
        }
    },

    computed: {
        matchedAttribute() {
            if (this.condition.attribute == '')
                return;

            let self = this;

            let attributeIndex = this.attributeTypeIndexes[this.condition.attribute.split("|")[0]];

            let matchedAttribute = this.conditionAttributes[attributeIndex]['children'].filter(function (attribute) {
                return attribute.key == self.condition.attribute;
            });

            if (matchedAttribute[0]['type'] == 'multiselect' || matchedAttribute[0]['type'] == 'checkbox') {
                this.condition.value = this.condition.value
                    ? (Array.isArray(this.condition.value) ? this.condition.value : [])
                    : [];
            }

            return matchedAttribute[0];
        }
    },

    methods: {
        removeCondition() {
            this.$emit('onRemoveCondition', this.condition)
        },
    }
})
</script>

<template>
                <div class="mt-4 flex justify-between gap-4">
                    <div class="flex flex-1 gap-4 max-sm:flex-1 max-sm:flex-wrap">
                        <select
                            :name="['conditions[' + index + '][attribute]']"
                            :id="['conditions[' + index + '][attribute]']"
                            class="custom-select min:w-1/3 flex h-10 w-1/3 rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 ltr:pr-10 rtl:pl-10 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                            v-model="condition.attribute"
                        >
                            <option value="">{{ $t('admin::app.marketing.promotions.catalog-rules.edit.choose-condition-to-add') }}</option>

                            <optgroup
                                v-for='(conditionAttribute, index) in conditionAttributes'
                                :label="conditionAttribute.label"
                            >
                                <option
                                    v-for='(childAttribute, index) in conditionAttribute.children'
                                    :value="childAttribute.key"
                                    :text="childAttribute.label"
                                >
                                </option>
                            </optgroup>
                        </select>

                        <select
                            :name="['conditions[' + index + '][operator]']"
                            class="custom-select min:w-1/3 flex h-10 w-1/3 rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 ltr:pr-10 rtl:pl-10 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                            v-model="condition.operator"
                            v-if="matchedAttribute"
                        >
                            <option
                                v-for='operator in conditionOperators[matchedAttribute.type]'
                                :value="operator.operator"
                                :text="operator.label"
                            >
                            </option>
                        </select>

                        <div v-if="matchedAttribute">
                            <input
                                type="hidden"
                                :name="['conditions[' + index + '][attribute_type]']"
                                v-model="matchedAttribute.type"
                            >

                            <div v-if="matchedAttribute.key == 'product|category_ids'">
                                <TreeView input-type="checkbox" selection-type="individual" id-field="id" :name-field="'conditions[' + index + '][value]'" value-field="id" :items="matchedAttribute.options" :value="condition.value" :fallback-locale="$config('app.fallback_locale')" />
    </div>

                            <div v-else>
                                <div
                                    v-if="matchedAttribute.type == 'text'
                                        || matchedAttribute.type == 'price'
                                        || matchedAttribute.type == 'decimal'
                                        || matchedAttribute.type == 'integer'"
                                >
                                    <v-field
                                        :name="`conditions[${index}][value]`"
                                        v-slot="{ field, errorMessage}"
                                        :id="`conditions[${index}][value]`"
                                        :rules="matchedAttribute.type == 'price' ? 'regex:^[0-9]+(\.[0-9]+)?$' : ''
                                            || matchedAttribute.type == 'decimal' ? 'regex:^[0-9]+(\.[0-9]+)?$' : ''
                                            || matchedAttribute.type == 'integer' ? 'regex:^[0-9]+(\.[0-9]+)?$' : ''
                                            || matchedAttribute.type == 'text' ? 'regex:^([A-Za-z0-9_ \'\-]+)$' : ''"
                                        :label="$t('admin::app.marketing.promotions.catalog-rules.edit.conditions')"
                                        v-model="condition.value"
                                    >
                                        <input
                                            type="text"
                                            :class="{ 'border border-red-500': errorMessage }"
                                            class="min:w-1/3 flex h-10 w-72.25 rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 ltr:pr-10 rtl:pl-10 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                            v-bind="field"
                                        />
                                    </v-field>

                                    <v-error-message
                                        :name="`conditions[${index}][value]`"
                                        class="mt-1 text-xs italic text-red-500"
                                        as="p"
                                    >
                                    </v-error-message>
                                </div>

                                <div v-if="matchedAttribute.type == 'date'">
                                    <DatePicker class="w-35!" :allow-input="false">
                                        <input
                                            type="date"
                                            class="flex min-h-9.75 w-full rounded-md border px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400"
                                            :name="['conditions[' + index + '][value]']"
                                            v-model="condition.value"
                                        />
                                    </DatePicker>
    </div>

                                <div v-if="matchedAttribute.type == 'datetime'">
                                    <DatePicker class="w-35!" :allow-input="false">
                                        <input
                                            type="datetime"
                                            class="flex min-h-9.75 w-full rounded-md border px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400"
                                            :name="['conditions[' + index + '][value]']"
                                            v-model="condition.value"
                                        />
                                    </DatePicker>
    </div>

                                <div v-if="matchedAttribute.type == 'boolean'">
                                    <select
                                        :name="['conditions[' + index + '][value]']"
                                        class="custom-select inline-flex max-h-10 w-full max-w-49 cursor-pointer appearance-none items-center justify-between gap-x-1 rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all marker:shadow-sm hover:border-gray-400 focus:outline-hidden focus:ring-2 focus:ring-black ltr:pl-3 rtl:pr-3 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                        v-model="condition.value"
                                    >
                                        <option value="1">
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.edit.yes') }}
    </option>

                                        <option value="0">
                                            {{ $t('admin::app.marketing.promotions.catalog-rules.edit.no') }}
    </option>
                                    </select>
                                </div>

                                <div v-if="matchedAttribute.type == 'select' || matchedAttribute.type == 'radio'">
                                    <select
                                        :name="['conditions[' + index + '][value]']"
                                        class="custom-select min:w-1/3 flex h-10 w-72.25 rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 ltr:pr-10 rtl:pl-10 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                        v-if="matchedAttribute.key != 'catalog|state'"
                                        v-model="condition.value"
                                    >
                                        <option
                                            v-for='option in matchedAttribute.options'
                                            :value="option.id"
                                            :text="option.admin_name"
                                        >
                                        </option>
                                    </select>

                                    <select
                                        :name="['conditions[' + index + '][value]']"
                                        class="custom-select min:w-1/3 flex h-10 w-72.25 rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 ltr:pr-10 rtl:pl-10 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                        v-model="condition.value"
                                        v-else
                                    >
                                        <optgroup
                                            v-for='option in matchedAttribute.options'
                                            :label="option.admin_name"
                                        >
                                            <option
                                                v-for='state in option.states'
                                                :value="state.code"
                                                :text="state.admin_name"
                                            >
                                            </option>
                                        </optgroup>
                                    </select>
                                </div>

                                <div v-if="matchedAttribute.type == 'multiselect' || matchedAttribute.type == 'checkbox'">
                                    <select
                                        :name="['conditions[' + index + '][value][]']"
                                        class="custom-select min:w-1/3 flex h-10 w-72.25 rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 ltr:pr-10 rtl:pl-10 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                        v-model="condition.value"
                                        multiple
                                    >
                                        <option
                                            v-for='option in matchedAttribute.options'
                                            :value="option.id"
                                            :text="option.admin_name"
                                        >
                                        </option>
                                    </select>
                                </div>
                            </div>
                        </div>
                    </div>

                    <span
                        class="icon-delete max-w-9 max-h-9 cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-100 dark:hover:bg-gray-950 max-sm:place-self-center"
                        @click="removeCondition"
                    >
                    </span>
                </div>
</template>
